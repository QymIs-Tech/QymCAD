// A BODY FROM FACES RECOGNISED ON A MESH: the entries and the putting together. The recognition finds the
// surfaces, the corners and edges where they meet and the loops that bound each face. A vertex is made per corner and
// an edge per edge in `recognised_edges.cpp` - an exact line, circle or ellipse, or where the recognition found none a
// B-spline or a polyline through the edge's points, trimmed at its corners; the surfaces are made in
// `recognised_surfaces.cpp` and the faces on them in `recognised_faces.cpp`. Here the faces and the regions left as
// triangles are put together on their shared edges, sewn only where sides do not pair up, and a closed shell made a
// solid. Every face and edge of the result is Positional.

#include "recognised.hpp"

#include <OSD_Parallel.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepGProp.hxx>
#include <BRepLib.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <Geom_Line.hxx>
#include <ShapeFix_Shell.hxx>
#include <ShapeFix_Solid.hxx>
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Iterator.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Solid.hxx>
#include <TopoDS_Vertex.hxx>
#include <Standard_Integer.hxx>
#include <gp_Pnt.hxx>

#include <algorithm>
#include <map>
#include <unordered_map>
#include <NCollection_List.hxx>
#include "collections.hpp"

namespace {

/// The step a triangle with its corners on one line is told by: the cross product of two of its sides no longer than
/// this (mm^2) makes no area.
constexpr double QYM_LINE_AREA = 1.0e-18;
/// Two corners closer than this (mm) are one place, and a new side between them is no side.
constexpr double QYM_SAME_CORNER = 1.0e-12;
/// How deep the sides through the middle corners of flat triangles are followed.
constexpr int QYM_THROUGH_DEPTH = 64;
/// The sewing closes gaps of this many steps of tolerance.
constexpr double QYM_SEW_STEPS = 10.0;

/// The least step of tolerance the body is built to (mm), whatever the recognition asks.
constexpr double QYM_LEAST_STEP = 1.0e-7;

/// A corner of the mesh told by the bits of its coordinates, -0 and +0 one corner.
struct QymBits {
    uint64_t x;
    uint64_t y;
    uint64_t z;
    bool operator==(const QymBits& o) const noexcept { return x == o.x && y == o.y && z == o.z; }
};

struct QymBitsHash {
    size_t operator()(const QymBits& k) const noexcept {
        return std::hash<uint64_t>()(k.x * 0x9E3779B97F4A7C15ULL ^ k.y * 0xC2B2AE3D27D4EB4FULL ^ k.z);
    }
};

QymBits qym_bits_of(const QymPoint3& p) {
    QymBits k{0, 0, 0};
    const double x = p.x + 0.0;
    const double y = p.y + 0.0;
    const double z = p.z + 0.0;
    std::memcpy(&k.x, &x, sizeof x);
    std::memcpy(&k.y, &y, sizeof y);
    std::memcpy(&k.z, &z, sizeof z);
    return k;
}

/// Two vertices, in order, told by their kernel elements.
struct QymCornerPair {
    const void* from;
    const void* to;
    bool operator<(const QymCornerPair& o) const noexcept { return from != o.from ? from < o.from : to < o.to; }
};

QymCornerPair qym_pair_of(const TopoDS_Vertex& a, const TopoDS_Vertex& b) {
    return QymCornerPair{a.TShape().get(), b.TShape().get()};
}

/// What a triangle of a region left as mesh is: whole, with its corners on one line, or with two corners at one place.
enum class QymLooseState { Whole, Flat, Point };

/// A triangle of a region left as mesh on the corners of the body.
struct QymLooseTriangle {
    TopoDS_Vertex corners[3];
    QymLooseState state = QymLooseState::Whole;
};

/// A face a triangle of a region left as mesh became, and the place of the triangle among the loose ones.
struct QymLooseFace {
    TopoDS_Face face;
    size_t triangle;
};

/// THE BORDER OF THE MESH ITSELF: the edges of the ask with nothing past them. A mesh that does not close - a scanned
/// skin, a sheet - has them, no second face will ever meet them, and none is a side the shell failed to close at.
QymShapeSet qym_border_of(const QymRecognisedAsk& ask, const QymRecognisedFaces& built) {
    QymShapeSet border;
    for (size_t e = 0; e < built.edges.size(); ++e)
        if (ask.edges.ptr[e].right.tag == QymRecSideTag::Open && !built.edges[e].IsNull()) border.Add(built.edges[e]);
    return border;
}

/// The parts of a shell no edge joins, the closed ones made solids: what the sewing would hand back, on the edges the
/// faces share already. `by` holds the faces of every edge of the shell.
TopoDS_Shape qym_parts_of(const TopoDS_Shell& shell, const QymShapeAncestors& by) {
    BRep_Builder B;
    TopoDS_Compound all;
    B.MakeCompound(all);
    TopoDS_Shape last;
    int count = 0;
    QymShapeSet seen;
    for (TopoDS_Iterator it(shell); it.More(); it.Next()) {
        if (!seen.Add(it.Value())) continue;
        TopoDS_Shell part;
        B.MakeShell(part);
        bool closed = true;
        std::vector<TopoDS_Shape> reached{it.Value()};
        while (!reached.empty()) {
            const TopoDS_Face face = TopoDS::Face(reached.back());
            reached.pop_back();
            B.Add(part, face);
            for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next()) {
                const TopoDS_Edge& side = TopoDS::Edge(ex.Current());
                if (BRep_Tool::Degenerated(side)) continue;
                const QymShapeList& on = by.FindFromKey(side);
                closed = closed && (on.Extent() > 1 || BRep_Tool::IsClosed(side, face));
                for (QymShapeList::Iterator next(on); next.More(); next.Next())
                    if (seen.Add(next.Value())) reached.push_back(next.Value());
            }
        }
        last = part;
        if (closed) {
            part.Closed(true);
            ShapeFix_Solid fs;
            const TopoDS_Solid solid = fs.SolidFromShell(part);
            if (!solid.IsNull()) last = solid;
        }
        B.Add(all, last);
        ++count;
    }
    return count == 1 ? last : TopoDS_Shape(all);
}

/// The shell put together without sewing, and the triangles in it.
struct QymDirect {
    TopoDS_Shell shell;
    size_t triangles = 0;
    std::vector<QymLooseFace> loose_faces;
};

/// THE BODY WITHOUT SEWING. Every edge between two faces is one edge already, made once; the regions left as mesh go in
/// as their triangles on the same corners and the same sides: an edge beside such a region is cut into the mesh's own
/// sides, and its points are the mesh's corners to the last bit. So the shell is put together as it stands. Sewing it
/// instead cut and merged those sides and laid them on the faces again by searching the surface: measured on a smooth
/// handle, 12 walls came out of it with loops crossing themselves and the body was refused, and it took 12 to 16 s of a
/// build. A solid where every side pairs up; where the sides left over are the mesh's own border, the skin as it
/// stands: a sewing would look for a second side to each of them and find none; otherwise the shell, its free sides
/// left for the sewing, or nothing when a triangle could not be laid.
TopoDS_Shape qym_put_together(const QymContext& cx, const QymRecognisedAsk& ask, const QymRecognisedFaces& built,
                              const std::vector<QymTriangle3>& loose, QymDirect& direct) {
    BRep_Builder B;
    std::unordered_map<QymBits, TopoDS_Vertex, QymBitsHash> corner_at;
    std::map<QymCornerPair, TopoDS_Edge> side_of;
    // the sides of the edges beside the mesh, by their two corners
    for (size_t e = 0; e < built.edges.size(); ++e) {
        const QymRecEdge& edge = ask.edges.ptr[e];
        if (edge.curve.tag != QymRecCurveTag::Polyline || built.edges[e].IsNull()) continue;
        if (edge.ends.tag != QymRecEndsTag::Between || edge.points.len != 2) continue;
        const TopoDS_Vertex& a = built.corners[edge.ends.between.start];
        const TopoDS_Vertex& z = built.corners[edge.ends.between.end];
        corner_at.emplace(qym_bits_of(edge.points.ptr[0]), a);
        corner_at.emplace(qym_bits_of(edge.points.ptr[1]), z);
        side_of.emplace(qym_pair_of(a, z), built.edges[e]);
    }
    TopoDS_Shell shell;
    B.MakeShell(shell);
    for (const TopoDS_Face& face : built.faces) B.Add(shell, face);
    std::vector<QymLooseTriangle> tri(loose.size());
    // A TRIANGLE WITH ITS THREE CORNERS ON ONE LINE makes no face, and its long side is then a side of one face only:
    // the neighbour across that side runs through the middle corner instead, as the triangle's two short sides do. Two
    // corners at one place make no side at all, and the triangle just drops out.
    std::map<QymCornerPair, TopoDS_Vertex> through;
    std::unordered_map<const void*, gp_Pnt> at_mesh;  // where each corner stands on the mesh
    for (size_t t = 0; t < loose.size(); ++t) {
        qym_hear_at(cx, t);
        for (int k = 0; k < 3; ++k) {
            const QymPoint3& q = loose[t].corners[k];
            auto hit = corner_at.find(qym_bits_of(q));
            if (hit == corner_at.end()) {
                TopoDS_Vertex v;
                B.MakeVertex(v, qym_pnt(q), built.step);
                hit = corner_at.emplace(qym_bits_of(q), v).first;
            }
            tri[t].corners[k] = hit->second;
            at_mesh.emplace(hit->second.TShape().get(), qym_pnt(q));
        }
        const TopoDS_Vertex* c = tri[t].corners;
        if (c[0].IsSame(c[1]) || c[1].IsSame(c[2]) || c[2].IsSame(c[0])) {
            tri[t].state = QymLooseState::Point;
            continue;
        }
        const gp_Pnt p0 = BRep_Tool::Pnt(c[0]);
        const gp_Pnt p1 = BRep_Tool::Pnt(c[1]);
        const gp_Pnt p2 = BRep_Tool::Pnt(c[2]);
        if (gp_Vec(p0, p1).Crossed(gp_Vec(p0, p2)).Magnitude() > QYM_LINE_AREA) continue;
        tri[t].state = QymLooseState::Flat;
        // the middle corner: the one away from the longest side's ends
        const double l[3] = {p0.Distance(p1), p1.Distance(p2), p2.Distance(p0)};
        const int longest = static_cast<int>(std::max_element(l, l + 3) - l);
        const TopoDS_Vertex& a = c[longest];
        const TopoDS_Vertex& z = c[(longest + 1) % 3];
        const TopoDS_Vertex& mid = c[(longest + 2) % 3];
        through.emplace(qym_pair_of(a, z), mid);
        through.emplace(qym_pair_of(z, a), mid);
    }
    // the sides from `from` to `to`, through the middle corners of the flat triangles on it
    const std::function<bool(const TopoDS_Vertex&, const TopoDS_Vertex&, TopoDS_Wire&, int)> run =
        [&](const TopoDS_Vertex& from, const TopoDS_Vertex& to, TopoDS_Wire& w, int depth) -> bool {
        if (depth < QYM_THROUGH_DEPTH) {
            const auto mid = through.find(qym_pair_of(from, to));
            if (mid != through.end()) return run(from, mid->second, w, depth + 1) && run(mid->second, to, w, depth + 1);
        }
        const auto there = side_of.find(qym_pair_of(from, to));
        if (there != side_of.end()) {
            B.Add(w, there->second);
            return true;
        }
        const auto back = side_of.find(qym_pair_of(to, from));
        if (back != side_of.end()) {
            B.Add(w, TopoDS::Edge(back->second.Reversed()));
            return true;
        }
        // a new side runs between the mesh's own corners, where a corner shared with a face may stand off them by its
        // tolerance
        const auto mesh_of = [&](const TopoDS_Vertex& v) {
            const auto it = at_mesh.find(v.TShape().get());
            return it != at_mesh.end() ? it->second : BRep_Tool::Pnt(v);
        };
        const gp_Pnt pa = mesh_of(from);
        const gp_Pnt pz = mesh_of(to);
        if (pa.Distance(pz) <= QYM_SAME_CORNER) return false;
        BRepBuilderAPI_MakeEdge mk(new Geom_Line(pa, gp_Dir(gp_Vec(pa, pz))), from, to, 0.0, pa.Distance(pz));
        if (!mk.IsDone()) return false;
        side_of.emplace(qym_pair_of(from, to), mk.Edge());
        B.Add(w, mk.Edge());
        return true;
    };
    size_t lost = 0;
    size_t made = 0;
    for (size_t t = 0; t < loose.size(); ++t) {
        qym_hear_at(cx, t);
        if (tri[t].state != QymLooseState::Whole) continue;
        TopoDS_Wire w;
        B.MakeWire(w);
        bool whole = true;
        for (int k = 0; k < 3 && whole; ++k) whole = run(tri[t].corners[k], tri[t].corners[(k + 1) % 3], w, 0);
        if (!whole) {
            ++lost;
            continue;
        }
        w.Closed(true);
        // the triangle's own plane: the plane through its wire is searched for on the curves of its sides, and a side
        // shared with a face ends in a corner off the mesh by its tolerance
        const gp_Pnt m0 = qym_pnt(loose[t].corners[0]);
        const gp_Pnt m1 = qym_pnt(loose[t].corners[1]);
        const gp_Pnt m2 = qym_pnt(loose[t].corners[2]);
        BRepBuilderAPI_MakeFace mf(gp_Pln(m0, gp_Dir(gp_Vec(m0, m1).Crossed(gp_Vec(m0, m2)))), w, true);
        if (!mf.IsDone()) {
            ++lost;
            continue;
        }
        B.Add(shell, mf.Face());
        direct.loose_faces.push_back(QymLooseFace{mf.Face(), t});
        ++made;
    }
    if (lost != 0) return TopoDS_Shape();
    qym_hear(cx);
    // does every side pair up: two faces on it, or one face it closes on itself (a seam); or is it the mesh's border
    const QymShapeSet border = qym_border_of(ask, built);
    QymShapeAncestors by;
    TopExp::MapShapesAndUniqueAncestors(shell, TopAbs_EDGE, TopAbs_FACE, by);
    int open = 0;
    bool skin = false;
    for (int i = 1; i <= by.Extent(); ++i) {
        const TopoDS_Edge& side = TopoDS::Edge(by.FindKey(i));
        if (BRep_Tool::Degenerated(side)) continue;
        const QymShapeList& on = by(i);
        if (on.Extent() == 2) continue;
        if (on.Extent() == 1 && BRep_Tool::IsClosed(side, TopoDS::Face(on.First()))) continue;
        if (on.Extent() == 1 && border.Contains(side)) {
            skin = true;
            continue;
        }
        ++open;
    }
    direct.shell = shell;
    direct.triangles = made;
    if (open != 0) return TopoDS_Shape();
    qym_hear(cx);
    shell.Closed(!skin);
    BRepLib::UpdateTolerances(shell, false);
    if (skin) return qym_parts_of(shell, by);
    ShapeFix_Solid fs;
    return fs.SolidFromShell(shell);
}

/// THE REGIONS LEFT AS MESH, where the body could not be put together: one shell of their triangles, the edges between
/// them shared from the start and neighbours on one plane one face, so that the sewing has only the borders of the
/// patches to meet. Every triangle a face of its own made the sewing match every side of every one: on a mesh of 225
/// 154 triangles 300 s of a 360 s build. Where that way does not come through, every triangle goes in as a flat face.
void qym_patches(const QymContext& cx, const std::vector<QymTriangle3>& loose, std::vector<TopoDS_Shape>& patches,
                 std::vector<TopoDS_Face>& faces, uint32_t& dropped) {
    std::vector<gp_Pnt> corners;
    std::vector<QymTriangle> soup;
    corners.reserve(3 * loose.size());
    soup.reserve(loose.size());
    for (const QymTriangle3& t : loose) {
        const uint32_t first = static_cast<uint32_t>(corners.size());
        for (const QymPoint3& p : t.corners) corners.push_back(qym_pnt(p));
        soup.push_back(QymTriangle{{first, first + 1, first + 2}});
    }
    size_t lost = 0;
    TopoDS_Shape shells;
    const QymStatus shared = qym_guarded("recognised/patches", [&]() -> QymStatus {
        shells = qym_mesh_shells(cx, corners, soup, QymMeshUse::Patch, lost);
        return qym_ok();
    });
    // a stop is no way that did not come through: no triangle is laid after it
    qym_hear(cx);
    if (qym_is_ok(shared) && !shells.IsNull()) {
        dropped += static_cast<uint32_t>(lost);
        for (TopoDS_Iterator it(shells); it.More(); it.Next()) patches.push_back(it.Value());
        return;
    }
    size_t looked = 0;
    for (const QymTriangle3& t : loose) {
        qym_hear_at(cx, looked++);
        const gp_Pnt a = qym_pnt(t.corners[0]);
        const gp_Pnt b = qym_pnt(t.corners[1]);
        const gp_Pnt c = qym_pnt(t.corners[2]);
        if (gp_Vec(a, b).Crossed(gp_Vec(a, c)).Magnitude() <= QYM_LINE_AREA) {
            ++dropped;
            continue;
        }
        BRepBuilderAPI_MakePolygon w(a, b, c, true);
        if (!w.IsDone()) {
            ++dropped;
            continue;
        }
        BRepBuilderAPI_MakeFace mf(w.Wire(), true);
        if (mf.IsDone())
            faces.push_back(mf.Face());
        else
            ++dropped;
    }
}

/// What the sewing of a recognised body is handed: the shell put together with sides left open, or, where it could not
/// be, the faces and the patches apart.
struct QymToSew {
    const QymDirect& direct;
    const std::vector<TopoDS_Face>& faces;
    const std::vector<TopoDS_Shape>& patches;
};

/// SEWN, AND A CLOSED SHELL MADE A SOLID; the sides no second face met counted. The stop of `cx` is heard within the
/// sewing and the mending of every shell.
TopoDS_Shape qym_sew(const QymContext& cx, const QymToSew& given, double step, QymRecognisedOut& report) {
    BRep_Builder B;
    BRepBuilderAPI_Sewing sew(QYM_SEW_STEPS * step);
    if (!given.direct.shell.IsNull()) {
        // only the sides that did not pair up are free to the sewing: the rest are shared already
        sew.Add(given.direct.shell);
    } else {
        for (const TopoDS_Face& face : given.faces) sew.Add(face);
        for (const TopoDS_Shape& patch : given.patches) sew.Add(patch);
    }
    qym_perform_sewing(cx, sew);
    report.free_edges = static_cast<uint32_t>(sew.NbFreeEdges());
    const TopoDS_Shape sewn = sew.SewedShape();
    if (sewn.IsNull()) return TopoDS_Shape();
    TopoDS_Compound bodies;
    B.MakeCompound(bodies);
    TopoDS_Shape only;
    int n = 0;
    for (TopExp_Explorer ex(sewn, TopAbs_SHELL); ex.More(); ex.Next()) {
        ShapeFix_Shell fsh(TopoDS::Shell(ex.Current()));
        fsh.SetPrecision(step);
        const occ::handle<QymProgress> heard = new QymProgress(cx.stop);
        fsh.Perform(heard->Start());
        qym_hear(cx);
        TopoDS_Shape piece = fsh.Shell();
        // A SHELL THE SEWING CLOSED STAYS CLOSED: where the mending cannot orient it, it hands back a shell that no
        // longer closes - measured on gears 5, 9 and 13 of a box of gears, every edge shared by two faces before it,
        // the shell open after, and the body a shell of the right volume - and then the sewn one is taken
        // AND A SOUND ONE STAYS SOUND: the mending remade one face of 416 of a rough mesh with its loop turned back on
        // itself, and the whole body was refused for it
        const bool opened = !BRep_Tool::IsClosed(piece) && BRep_Tool::IsClosed(ex.Current());
        if (opened || (!BRepCheck_Analyzer(piece).IsValid() && BRepCheck_Analyzer(ex.Current()).IsValid()))
            piece = ex.Current();
        if (BRep_Tool::IsClosed(piece)) {
            ShapeFix_Solid fs;
            const TopoDS_Solid solid = fs.SolidFromShell(TopoDS::Shell(piece));
            if (!solid.IsNull()) piece = solid;
        }
        B.Add(bodies, piece);
        only = piece;
        ++n;
    }
    if (n == 1) return only;
    if (n > 1) return bodies;
    // NO SHELL CAME OUT OF SEWING: a single face closed on itself - a torus, a sphere - is left a face; it goes into a
    // shell of its own and, closed, becomes a solid
    TopoDS_Shell shell;
    B.MakeShell(shell);
    for (TopExp_Explorer ex(sewn, TopAbs_FACE); ex.More(); ex.Next()) B.Add(shell, ex.Current());
    shell.Closed(BRep_Tool::IsClosed(shell));
    if (shell.Closed()) {
        ShapeFix_Solid fs;
        const TopoDS_Solid solid = fs.SolidFromShell(shell);
        if (!solid.IsNull()) return solid;
    }
    return sewn;
}

/// The refusal of a recognition at `stage`.
QymStatus qym_not_recognised(QymRecogniseStage stage, const char* what) {
    QymReasonFacts facts = qym_facts();
    facts.mesh_not_recognised.stage = stage;
    return qym_refuse_with(QymReason::MeshNotRecognised, facts, "recognised", what);
}

/// Every place the ask names inside the ask: corners of edges, faces beside them, edges of loops.
QymStatus qym_places_hold(const QymRecognisedAsk& ask) {
    if (!qym_slice_ok(ask.faces) || !qym_slice_ok(ask.edges) || !qym_slice_ok(ask.vertices))
        return qym_fault("recognised", "null list of faces, edges or vertices");
    for (const QymRecEdge& e : qym_items(ask.edges)) {
        if (!qym_slice_ok(e.points)) return qym_fault("recognised", "null list of points of an edge");
        if (e.ends.tag == QymRecEndsTag::Between &&
            (e.ends.between.start >= ask.vertices.len || e.ends.between.end >= ask.vertices.len))
            return qym_fault("recognised", "an edge names a corner past the vertices");
    }
    for (const QymRecFace& f : qym_items(ask.faces)) {
        if (f.tag == QymRecFaceTag::Mesh) {
            if (!qym_slice_ok(f.mesh.triangles)) return qym_fault("recognised", "null list of triangles");
            continue;
        }
        if (!qym_slice_ok(f.surface.loops)) return qym_fault("recognised", "null list of loops");
        for (const QymRecLoop& l : qym_items(f.surface.loops)) {
            if (!qym_slice_ok(l.uses)) return qym_fault("recognised", "null list of edges of a loop");
            for (const QymEdgeUse& u : qym_items(l.uses))
                if (u.edge >= ask.edges.len) return qym_fault("recognised", "a loop names an edge past the edges");
        }
    }
    return qym_ok();
}

// --- the trial of the faces, face by face ----------------------------------------------------------------------------

/// The area a face takes of its surface (mm^2), exact: a face on a sphere or a fitted wall is not its triangles.
double qym_face_area(const TopoDS_Shape& face) {
    GProp_GProps props;
    // to a thousandth, as the released kernel asked it: at the default precision the area of a B-spline face came out
    // 5 to 20 % off, past the share a recognised face must hold of its region, and every lofted, helical and coiled
    // wall stayed mesh
    BRepGProp::SurfaceProperties(face, props, 1.0e-3);
    return std::abs(props.Mass());
}

/// The area of a triangle of a region left as mesh (mm^2).
double qym_triangle_area(const QymTriangle3& t) {
    const gp_Pnt a = qym_pnt(t.corners[0]);
    return 0.5 * gp_Vec(a, qym_pnt(t.corners[1])).Crossed(gp_Vec(a, qym_pnt(t.corners[2]))).Magnitude();
}

/// A face or a patch handed to the sewing, and the place in the ask of the face it stands for.
struct QymOwnedInput {
    TopoDS_Shape shape;
    uint32_t place;
};

/// What a trial works with: the context of the call, and the step the body is to be drawn at.
struct QymTrial {
    const QymContext& cx;
    const QymDrawnAt& drawn;
};

/// Whether a trial left something else to mend: a side unsewn, or a face not built.
bool qym_open_still(const std::vector<QymFaceTriedRow>& rows) {
    const auto open = [](const QymFaceTriedRow& row) { return row.unsewn != 0 || row.build == QymFaceBuilt::Failed; };
    return std::any_of(rows.begin(), rows.end(), open);
}

/// THE FACES THE KERNEL'S OWN CHECK FINDS BROKEN in the body, told as not built: a loop that crosses itself or turns
/// back on itself. One such face of 416 had the whole body of a rough mesh refused. `owner` holds the place in the ask
/// of every face of the body. The check takes 0.3 s of a smooth handle of 106 faces and is asked where nothing else is
/// left to mend.
void qym_mark_broken(const QymContext& cx, const TopoDS_Shape& body, const QymPlaces& owner,
                     std::vector<QymFaceTriedRow>& rows) {
    if (qym_open_still(rows)) return;
    qym_hear(cx);
    const BRepCheck_Analyzer check(body, true, cx.parallel == QymParallel::Pool);
    if (check.IsValid()) return;
    for (TopExp_Explorer ex(body, TopAbs_FACE); ex.More(); ex.Next()) {
        const uint32_t* place = owner.Seek(ex.Current());
        if (place != nullptr && *place < rows.size() && !check.IsValid(ex.Current()))
            rows[*place].build = QymFaceBuilt::Failed;
    }
}

/// THE FACES THE DRAWING OF A SOUND BODY HAS A HOLE IN (`qym_not_filled`), told as not built: its shell is closed by
/// its edges, and the person sees through it - a rod of 64 sides with its corners moved by up to 0.02 mm came out
/// sound, one cylinder of its 40 faces without a triangle, and no finer step of the drawing gave it any. Asked of a
/// body put together, which the build hands out as it is: a sewn one is mended after its sewing, and a cylinder that
/// was not filled before the mending is filled after it.
void qym_mark_holed(const QymTrial& trial, const TopoDS_Shape& body, const QymPlaces& owner,
                    std::vector<QymFaceTriedRow>& rows) {
    if (qym_open_still(rows)) return;
    const QymShapeSet holed = qym_not_filled(trial.cx, body, trial.drawn);
    for (QymShapeSet::Iterator it(holed); it.More(); it.Next()) {
        const uint32_t* place = owner.Seek(it.Key());
        if (place != nullptr && *place < rows.size()) rows[*place].build = QymFaceBuilt::Failed;
    }
}

/// THE SIDES NO SECOND FACE MET, told against the faces of the ask: an edge of the sewn shape that bounds one face
/// only, is not a seam of it, not of the mesh's own `border` and has length, counts against the face of the ask whose
/// input that face is the image of; the faces broken in the sewn shape are told as not built.
void qym_count_unsewn(const QymContext& cx, BRepBuilderAPI_Sewing& sew, const std::vector<QymOwnedInput>& inputs,
                      const QymShapeSet& border, std::vector<QymFaceTriedRow>& rows) {
    const TopoDS_Shape sewn = sew.SewedShape();
    if (sewn.IsNull()) return;
    QymPlaces owner;
    for (const QymOwnedInput& in : inputs) {
        const TopoDS_Shape now = sew.IsModifiedSubShape(in.shape) ? sew.ModifiedSubShape(in.shape) : in.shape;
        for (TopExp_Explorer ex(now, TopAbs_FACE); ex.More(); ex.Next())
            if (!owner.IsBound(ex.Current())) owner.Bind(ex.Current(), in.place);
    }
    QymShapeIndex bordering;
    for (QymShapeSet::Iterator it(border); it.More(); it.Next()) {
        const TopoDS_Shape& was = it.Key();
        TopExp::MapShapes(sew.IsModifiedSubShape(was) ? sew.ModifiedSubShape(was) : was, TopAbs_EDGE, bordering);
    }
    QymShapeAncestors by;
    TopExp::MapShapesAndUniqueAncestors(sewn, TopAbs_EDGE, TopAbs_FACE, by);
    for (int i = 1; i <= by.Extent(); ++i) {
        const TopoDS_Edge& side = TopoDS::Edge(by.FindKey(i));
        const QymShapeList& on = by(i);
        if (BRep_Tool::Degenerated(side) || on.Extent() != 1 || bordering.Contains(side)) continue;
        const TopoDS_Face& face = TopoDS::Face(on.First());
        if (BRep_Tool::IsClosed(side, face)) continue;
        const uint32_t* place = owner.Seek(face);
        if (place != nullptr && *place < rows.size()) ++rows[*place].unsewn;
    }
    qym_mark_broken(cx, sewn, owner, rows);
}

/// The triangles of the regions left as mesh, and the place in the ask of the face each is of.
struct QymLoose {
    std::vector<QymTriangle3> triangles;
    std::vector<uint32_t> places;
};

/// THE FACES SEWN AS THE BUILD SEWS THEM, their free sides counted per face of the ask: the shell put together where
/// it stands (a closed one leaves no side free), sewn where it does not; where the regions left as mesh could not be
/// laid, the faces and each region's patches apart, so the sides of a patch are told against its own region.
void qym_trial_sewn(const QymTrial& trial, const QymRecognisedAsk& ask, const QymRecognisedFaces& built,
                    const QymLoose& loose, std::vector<QymFaceTriedRow>& rows) {
    const QymContext& cx = trial.cx;
    if (built.faces.empty() && loose.triangles.empty()) return;
    QymDirect direct;
    const TopoDS_Shape body = qym_put_together(cx, ask, built, loose.triangles, direct);
    std::vector<QymOwnedInput> inputs;
    for (size_t k = 0; k < built.faces.size(); ++k) inputs.push_back(QymOwnedInput{built.faces[k], built.places[k]});
    if (!body.IsNull()) {
        QymPlaces owner;
        for (const QymOwnedInput& in : inputs) owner.Bind(in.shape, in.place);
        for (const QymLooseFace& one : direct.loose_faces) owner.Bind(one.face, loose.places[one.triangle]);
        qym_mark_broken(cx, body, owner, rows);
        qym_mark_holed(trial, body, owner, rows);
        return;
    }
    BRepBuilderAPI_Sewing sew(QYM_SEW_STEPS * built.step);
    if (!direct.shell.IsNull()) {
        sew.Add(direct.shell);
        for (const QymLooseFace& one : direct.loose_faces)
            inputs.push_back(QymOwnedInput{one.face, loose.places[one.triangle]});
    } else {
        for (size_t k = 0; k < built.faces.size(); ++k) sew.Add(built.faces[k]);
        for (size_t place = 0; place < ask.faces.len; ++place) {
            const QymRecFace& f = ask.faces.ptr[place];
            if (f.tag != QymRecFaceTag::Mesh || f.mesh.triangles.len == 0) continue;
            const std::vector<QymTriangle3> own(f.mesh.triangles.ptr, f.mesh.triangles.ptr + f.mesh.triangles.len);
            std::vector<TopoDS_Shape> patches;
            std::vector<TopoDS_Face> faces;
            uint32_t dropped = 0;
            qym_patches(cx, own, patches, faces, dropped);
            for (const TopoDS_Shape& patch : patches) {
                sew.Add(patch);
                inputs.push_back(QymOwnedInput{patch, static_cast<uint32_t>(place)});
            }
            for (const TopoDS_Face& face : faces) {
                sew.Add(face);
                inputs.push_back(QymOwnedInput{face, static_cast<uint32_t>(place)});
            }
        }
    }
    qym_perform_sewing(cx, sew);
    qym_count_unsewn(cx, sew, inputs, qym_border_of(ask, built), rows);
}

}  // namespace

extern "C" {

QymStatus qym_build_recognised(const QymContext* cx, const QymRecognisedAsk* ask, QymShape** out,
                               QymRecognisedOut* report) noexcept {
    return qym_guarded("recognised", [&]() -> QymStatus {
        const QymStatus need = qym_need(
            "recognised", {{"null context", cx}, {"null request", ask}, {"null output", out}, {"null report", report}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        const QymStatus places = qym_places_hold(*ask);
        if (!qym_is_ok(places)) return places;
        std::vector<QymTriangle3> loose;
        size_t surfaces = 0;
        for (const QymRecFace& f : qym_items(ask->faces)) {
            if (f.tag == QymRecFaceTag::Surface)
                ++surfaces;
            else
                for (const QymTriangle3& t : qym_items(f.mesh.triangles)) loose.push_back(t);
        }
        if (surfaces == 0 && loose.empty())
            return qym_not_recognised(QymRecogniseStage::Faces, "there is no face to build");
        QymRecognisedFaces built;
        built.step = std::max(ask->tolerance, QYM_LEAST_STEP);
        qym_edges_and_corners(*cx, *ask, built);
        qym_recognised_faces(*cx, *ask, built);
        QymRecognisedOut said{static_cast<uint32_t>(built.faces.size()), built.refused, 0, 0};
        QymDirect direct;
        TopoDS_Shape body;
        if (!built.faces.empty() || !loose.empty()) body = qym_put_together(*cx, *ask, built, loose, direct);
        if (!body.IsNull()) {
            said.faces_built = static_cast<uint32_t>(built.faces.size() + direct.triangles);
            *report = said;
            return qym_hand_out(qym_born(body), out, "recognised");
        }
        std::vector<TopoDS_Face> faces = built.faces;
        std::vector<TopoDS_Shape> patches;
        if (!loose.empty() && direct.shell.IsNull()) qym_patches(*cx, loose, patches, faces, said.loose_dropped);
        said.faces_built = static_cast<uint32_t>(faces.size() + direct.triangles);
        if (faces.empty() && patches.empty() && direct.shell.IsNull())
            return qym_not_recognised(QymRecogniseStage::Faces,
                                      built.lost_edges != 0
                                          ? "no face could be built: edges of its loops could not be made"
                                          : "no face could be built on its loops");
        const TopoDS_Shape sewn = qym_sew(*cx, QymToSew{direct, faces, patches}, built.step, said);
        if (sewn.IsNull()) return qym_not_recognised(QymRecogniseStage::Sew, "sewing the faces gave nothing");
        *report = said;
        return qym_hand_out(qym_born(sewn), out, "recognised");
    });
}

// THE TRIAL OF A RECOGNITION, FACE BY FACE, what its rounds ask: every face built on its surface as the build builds
// it, its area measured; a region left as mesh takes the area of its triangles; then the faces sewn as the build sews
// them and the sides no second face met told against the face each stands on; a face of a sound body put
// together that cannot be drawn whole at `drawn` told as not built. Nothing is handed out but the rows.
QymStatus qym_try_recognised(const QymContext* cx, const QymRecognisedAsk* ask, const QymDrawnAt* drawn,
                             QymRows** rows) noexcept {
    return qym_guarded("recognised/trial", [&]() -> QymStatus {
        const QymStatus need = qym_need("recognised/trial", {{"null context", cx},
                                                             {"null request", ask},
                                                             {"null drawing step", drawn},
                                                             {"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        if (!(drawn->deflection > 0.0)) return qym_not_above_zero(QymSizeName::Distance, "recognised/trial");
        if (!(drawn->angle > 0.0)) return qym_not_above_zero(QymSizeName::Angle, "recognised/trial");
        *rows = nullptr;
        const QymStatus places = qym_places_hold(*ask);
        if (!qym_is_ok(places)) return places;
        std::vector<QymFaceTriedRow> tried(ask->faces.len, QymFaceTriedRow{QymFaceBuilt::Failed, 0, 0.0});
        QymLoose loose;
        for (size_t place = 0; place < ask->faces.len; ++place) {
            const QymRecFace& f = ask->faces.ptr[place];
            if (f.tag != QymRecFaceTag::Mesh) continue;
            double area = 0.0;
            for (const QymTriangle3& t : qym_items(f.mesh.triangles)) {
                area += qym_triangle_area(t);
                loose.triangles.push_back(t);
                loose.places.push_back(static_cast<uint32_t>(place));
            }
            tried[place] = QymFaceTriedRow{QymFaceBuilt::Built, 0, area};
        }
        QymRecognisedFaces built;
        built.step = std::max(ask->tolerance, QYM_LEAST_STEP);
        qym_edges_and_corners(*cx, *ask, built);
        qym_recognised_faces(*cx, *ask, built);
        // a face whose area cannot be measured took none of its surface
        const auto measured = [&](int i) {
            const auto k = static_cast<size_t>(i);
            // an exception does not cross the threads of the pool: the stop is thrown after all of them end
            if (qym_stop_asked(*cx)) return;
            double area = 0.0;
            (void)qym_guarded("recognised/area", [&]() -> QymStatus {
                area = qym_face_area(built.faces[k]);
                return qym_ok();
            });
            tried[built.places[k]] = QymFaceTriedRow{QymFaceBuilt::Built, 0, area};
        };
        OSD_Parallel::For(0, static_cast<int>(built.faces.size()), measured, cx->parallel != QymParallel::Pool);
        qym_hear(*cx);
        qym_trial_sewn(QymTrial{*cx, *drawn}, *ask, built, loose, tried);
        return qym_hand_out(qym_rows_of(std::move(tried)), rows, "recognised/trial");
    });
}

}  // extern "C"
