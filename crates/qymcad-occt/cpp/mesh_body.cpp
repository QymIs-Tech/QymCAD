// A TRIANGLE MESH MADE INTO A BODY: the shells of the mesh built from its triangles with their edges shared from the
// start (`qym_mesh_shells`, also read by `recognised.cpp` for the regions left as mesh), the sewing of separate
// triangles where that way does not come through, and the entry that makes a body of a mesh.
//
// This is the quick way to a body a person can cut, drill and sketch on: a polyhedron, not the cylinders and fillets
// the mesh approximates (those come from recognition, `recognised.cpp`). A shell that does not close comes back as a
// shell (a surface body), not refused.

#include "common.hpp"

#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <Geom_Plane.hxx>
#include <Poly_Triangulation.hxx>
#include <ShapeFix_Solid.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Iterator.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Solid.hxx>
#include <TopoDS_Vertex.hxx>

#include <algorithm>
#include <unordered_map>

namespace {

/// The share of the size of a mesh (the diagonal of its box, at least 1 mm) corners closer than which are one corner,
/// and the tolerance its edges and faces are made with.
constexpr double QYM_WELD_SHARE = 1.0e-6;
/// The share of the squared size below which the cross product of a triangle's sides counts as no area.
constexpr double QYM_AREA_SHARE = 1.0e-12;
/// How far from one two neighbouring triangles' normals may agree, and their corners stand off each other's plane as a
/// share of the size, and still be one flat face; the same share holds two sides of a border on one line.
constexpr double QYM_FLAT_SHARE = 1.0e-9;

/// A cell of the grid corners are welded on.
struct QymCell {
    int64_t x;
    int64_t y;
    int64_t z;
    bool operator==(const QymCell& o) const noexcept { return x == o.x && y == o.y && z == o.z; }
};

struct QymCellHash {
    size_t operator()(const QymCell& k) const noexcept {
        const uint64_t mixed = static_cast<uint64_t>(k.x) * 73856093ULL ^ static_cast<uint64_t>(k.y) * 19349663ULL ^
                               static_cast<uint64_t>(k.z) * 83492791ULL;
        return std::hash<uint64_t>()(mixed);
    }
};

/// The first two triangles on a side, and how many use it (a third makes the side not shared by exactly two).
struct QymMeshSide {
    int t0 = -1;
    int t1 = -1;
    int uses = 0;
};

/// A side of a face's border as the triangles' winding runs it.
struct QymRunSide {
    int from;
    int to;
};

/// The two faces on a side, the smaller first; `-2` for the second where the side is free or shared by three.
struct QymFacePair {
    int low;
    int high;
    bool operator!=(const QymFacePair& o) const noexcept { return low != o.low || high != o.high; }
};

/// An edge of the result, and the node it starts at.
struct QymRunEdge {
    TopoDS_Edge edge;
    int from;
};

/// Pieces joined into groups, each told by its root.
struct QymJoins {
    std::vector<int> up;
    explicit QymJoins(size_t n) : up(n) {
        for (size_t i = 0; i < n; ++i) up[i] = static_cast<int>(i);
    }
    int root(int x) {
        while (up[static_cast<size_t>(x)] != x) {
            up[static_cast<size_t>(x)] = up[static_cast<size_t>(up[static_cast<size_t>(x)])];
            x = up[static_cast<size_t>(x)];
        }
        return x;
    }
    void join(int a, int b) { up[static_cast<size_t>(root(a))] = root(b); }
};

/// The diagonal of the box of the corners, at least 1 mm: the size every share above is taken of.
double qym_size_of(const std::vector<gp_Pnt>& corners) {
    Bnd_Box box;
    for (const gp_Pnt& p : corners) box.Add(p);
    const double diag = box.IsVoid() ? 1.0 : std::sqrt(box.SquareExtent());
    return std::max(diag, 1.0);
}

/// A single solid handed back as itself, not wrapped in a compound of one.
TopoDS_Shape qym_alone_or_all(const TopoDS_Shape& all) {
    TopoDS_Shape only;
    int n = 0;
    for (TopoDS_Iterator it(all); it.More(); it.Next()) {
        only = it.Value();
        ++n;
    }
    return n == 1 ? only : all;
}

/// A FLAT FACE PER TRIANGLE, SEWN, closed into a solid where the shell closes, and neighbours lying in one plane merged
/// into one face. Measured on a closed sphere mesh: 1 848 triangles in 0.65 s, 19 320 in 7.1 s, 99 224 in 47 s - sewing
/// is most of it - with the volume of the mesh kept. Null when no triangle makes a face or the sewing gives nothing.
TopoDS_Shape qym_mesh_sewn(const QymContext& cx, const std::vector<gp_Pnt>& p,
                           const std::vector<QymTriangle>& triangles) {
    const double size = qym_size_of(p);
    BRepBuilderAPI_Sewing sew(QYM_WELD_SHARE * size);
    size_t faces = 0;
    size_t looked = 0;
    for (const QymTriangle& t : triangles) {
        qym_hear_at(cx, looked++);
        const uint32_t a = t.corners[0];
        const uint32_t b = t.corners[1];
        const uint32_t c = t.corners[2];
        if (a >= p.size() || b >= p.size() || c >= p.size()) continue;
        // a triangle with no area makes no face: two of its corners meet, or all three lie on a line
        const gp_Vec n = gp_Vec(p[a], p[b]).Crossed(gp_Vec(p[a], p[c]));
        if (n.Magnitude() <= QYM_AREA_SHARE * size * size) continue;
        BRepBuilderAPI_MakePolygon w(p[a], p[b], p[c], true);
        if (!w.IsDone()) continue;
        BRepBuilderAPI_MakeFace f(w.Wire(), true);
        if (!f.IsDone()) continue;
        sew.Add(f.Face());
        ++faces;
    }
    if (faces == 0) return TopoDS_Shape();
    qym_perform_sewing(cx, sew);
    const TopoDS_Shape sewn = sew.SewedShape();
    if (sewn.IsNull()) return TopoDS_Shape();
    TopoDS_Compound out;
    BRep_Builder bld;
    bld.MakeCompound(out);
    for (TopExp_Explorer ex(sewn, TopAbs_SHELL); ex.More(); ex.Next()) {
        const TopoDS_Shell& sh = TopoDS::Shell(ex.Current());
        TopoDS_Shape piece = sh;
        qym_hear(cx);
        if (BRep_Tool::IsClosed(sh)) {
            ShapeFix_Solid fix;
            const TopoDS_Solid solid = fix.SolidFromShell(sh);
            if (!solid.IsNull()) piece = solid;
        }
        bld.Add(out, piece);
    }
    qym_hear(cx);
    ShapeUpgrade_UnifySameDomain unify(out, true, true, false);
    unify.Build();
    return qym_alone_or_all(unify.Shape());
}

}  // namespace

void qym_perform_sewing(const QymContext& cx, BRepBuilderAPI_Sewing& sew) {
    const occ::handle<QymProgress> heard = new QymProgress(cx.stop);
    sew.Perform(heard->Start());
    qym_hear(cx);
}

// THE FACES ARE BUILT FROM THE MESH ITSELF, WITH THEIR EDGES SHARED FROM THE START, and nothing is sewn. Sewing found
// which sides of separate triangles meet, and that was most of the time: a sphere of 4 002 triangles took 1.47 s, 40
// 220 took 16.9 s and 201 198 took 104 s. Here the corners closer than the sewing's tolerance are welded on a grid of
// that size; neighbours on one plane are one face - its border the sides the face does not share with itself, sides of
// one line along the border between the same two faces one edge; each connected piece whose every side two triangles
// share is a solid, the rest a shell. Merging the faces of one plane afterwards by the kernel's own means took 10.8 s
// of the 201 198.
TopoDS_Shape qym_mesh_shells(const QymContext& cx, const std::vector<gp_Pnt>& corners,
                             const std::vector<QymTriangle>& triangles, QymMeshUse use, size_t& dropped) {
    if (corners.size() < 3 || triangles.empty()) return TopoDS_Shape();
    const bool solids = use == QymMeshUse::Body;
    // along the border of a patch every side stays an edge: they are to meet the sides of the faces beside it
    const bool border_runs = use == QymMeshUse::Body;
    const double size = qym_size_of(corners);
    const double tol = QYM_WELD_SHARE * size;
    // WELDED CORNERS: one node for the corners in one cell of the grid
    std::unordered_map<QymCell, int, QymCellHash> cell;
    cell.reserve(corners.size());
    std::vector<int> node(corners.size(), 0);
    std::vector<gp_XYZ> at;
    for (size_t i = 0; i < corners.size(); ++i) {
        qym_hear_at(cx, i);
        const gp_XYZ q = corners[i].XYZ();
        const QymCell k{std::llround(q.X() / tol), std::llround(q.Y() / tol), std::llround(q.Z() / tol)};
        auto it = cell.find(k);
        if (it == cell.end()) {
            at.push_back(q);
            it = cell.emplace(k, static_cast<int>(at.size()) - 1).first;
        }
        node[i] = it->second;
    }
    std::vector<QymTriangle> tri;
    std::vector<gp_XYZ> normal;
    tri.reserve(triangles.size());
    normal.reserve(triangles.size());
    size_t looked = 0;
    for (const QymTriangle& t : triangles) {
        qym_hear_at(cx, looked++);
        if (t.corners[0] >= corners.size() || t.corners[1] >= corners.size() || t.corners[2] >= corners.size())
            continue;
        const int na = node[t.corners[0]];
        const int nb = node[t.corners[1]];
        const int nc = node[t.corners[2]];
        const gp_XYZ n = (at[static_cast<size_t>(nb)] - at[static_cast<size_t>(na)])
                             .Crossed(at[static_cast<size_t>(nc)] - at[static_cast<size_t>(na)]);
        // a triangle with no area makes no face: two of its corners meet, or all three lie on a line
        if (na == nb || nb == nc || na == nc || n.Modulus() <= QYM_AREA_SHARE * size * size) {
            ++dropped;
            continue;
        }
        tri.push_back(QymTriangle{{static_cast<uint32_t>(na), static_cast<uint32_t>(nb), static_cast<uint32_t>(nc)}});
        normal.push_back(n / n.Modulus());
    }
    if (tri.empty()) return TopoDS_Shape();
    const size_t count = tri.size();
    const auto corner = [&](size_t t, int k) { return static_cast<int>(tri[t].corners[k % 3]); };
    const auto point = [&](int n) -> const gp_XYZ& { return at[static_cast<size_t>(n)]; };
    const int64_t span = static_cast<int64_t>(at.size()) + 1;
    const auto side_key = [&](int a, int b) {
        return static_cast<int64_t>(std::min(a, b)) * span + static_cast<int64_t>(std::max(a, b));
    };
    std::unordered_map<int64_t, QymMeshSide> sides;
    sides.reserve(count * 2);
    for (size_t t = 0; t < count; ++t) {
        qym_hear_at(cx, t);
        for (int k = 0; k < 3; ++k) {
            QymMeshSide& s = sides[side_key(corner(t, k), corner(t, k + 1))];
            if (s.uses == 0)
                s.t0 = static_cast<int>(t);
            else if (s.uses == 1)
                s.t1 = static_cast<int>(t);
            ++s.uses;
        }
    }
    QymJoins piece(count);
    QymJoins face(count);
    for (const auto& e : sides) {
        qym_hear_at(cx, looked++);
        const QymMeshSide& s = e.second;
        if (s.t1 < 0) continue;
        piece.join(s.t0, s.t1);
        if (s.uses != 2) continue;
        // one plane: the normals agree, and each triangle's corners lie on the other's plane
        const size_t a = static_cast<size_t>(s.t0);
        const size_t b = static_cast<size_t>(s.t1);
        if (normal[a].Dot(normal[b]) < 1.0 - QYM_FLAT_SHARE) continue;
        bool flat = true;
        for (int k = 0; k < 3 && flat; ++k)
            flat = std::abs((point(corner(b, k)) - point(corner(a, 0))).Dot(normal[a])) <= QYM_FLAT_SHARE * size;
        if (flat) face.join(s.t0, s.t1);
    }
    std::unordered_map<int, bool> closed;
    std::unordered_map<int, double> volume;
    for (const auto& e : sides) {
        auto it = closed.emplace(piece.root(e.second.t0), true).first;
        if (e.second.uses != 2) it->second = false;
    }
    for (size_t t = 0; t < count; ++t) {
        qym_hear_at(cx, looked++);
        volume[piece.root(static_cast<int>(t))] +=
            point(corner(t, 0)).Dot(point(corner(t, 1)).Crossed(point(corner(t, 2)))) / 6.0;
    }
    // THE BORDER SIDES of every face, as they run round it; the face on the other side of each, or -2 where none
    const auto other_face = [&](int a, int b, int f) {
        const QymMeshSide& s = sides[side_key(a, b)];
        if (s.uses != 2) return -2;  // free, or shared by three: an edge of its own either way
        const int g0 = face.root(s.t0);
        const int g1 = face.root(s.t1);
        return g0 == f ? g1 : g0;
    };
    std::unordered_map<int, std::vector<QymRunSide>> border;
    for (size_t t = 0; t < count; ++t) {
        qym_hear_at(cx, t);
        const int f = face.root(static_cast<int>(t));
        for (int k = 0; k < 3; ++k)
            if (other_face(corner(t, k), corner(t, k + 1), f) != f)
                border[f].push_back(QymRunSide{corner(t, k), corner(t, k + 1)});
    }
    // A NODE WHERE AN EDGE MAY GO STRAIGHT ON: exactly two border sides meet there, of the same two faces, on one line
    std::unordered_map<int, std::vector<int64_t>> at_node;
    for (const auto& fb : border) {
        for (const QymRunSide& ab : fb.second) {
            qym_hear_at(cx, looked++);
            const int64_t key = side_key(ab.from, ab.to);
            for (const int n : {ab.from, ab.to}) {
                std::vector<int64_t>& v = at_node[n];
                if (std::find(v.begin(), v.end(), key) == v.end()) v.push_back(key);
            }
        }
    }
    const auto faces_of = [&](int64_t key) {
        const QymMeshSide& s = sides[key];
        if (s.uses != 2) return QymFacePair{face.root(s.t0), -2};
        const int g0 = face.root(s.t0);
        const int g1 = face.root(s.t1);
        return QymFacePair{std::min(g0, g1), std::max(g0, g1)};
    };
    const auto ends_of = [&](int64_t key) {
        return QymRunSide{static_cast<int>(key / span), static_cast<int>(key % span)};
    };
    const auto passes = [&](int n) {
        const auto it = at_node.find(n);
        if (it == at_node.end() || it->second.size() != 2) return false;
        if (faces_of(it->second[0]) != faces_of(it->second[1])) return false;
        if (!border_runs && faces_of(it->second[0]).high == -2) return false;
        const QymRunSide one = ends_of(it->second[0]);
        const QymRunSide two = ends_of(it->second[1]);
        const int p = one.from == n ? one.to : one.from;
        const int q = two.from == n ? two.to : two.from;
        const gp_XYZ u = point(n) - point(p);
        const gp_XYZ w = point(q) - point(n);
        if (!(u.Modulus() > 0.0) || !(w.Modulus() > 0.0)) return false;
        return u.Crossed(w).Modulus() <= QYM_FLAT_SHARE * u.Modulus() * w.Modulus() && u.Dot(w) > 0.0;
    };
    // EDGES: one a run of border sides between two nodes an edge may not pass through, from its `from` node on
    BRep_Builder bld;
    std::unordered_map<int, TopoDS_Vertex> vertex;
    const auto vertex_at = [&](int n) {
        const auto it = vertex.find(n);
        if (it != vertex.end()) return it->second;
        TopoDS_Vertex v;
        bld.MakeVertex(v, gp_Pnt(point(n)), tol);
        return vertex.emplace(n, v).first->second;
    };
    const auto far_end = [&](int64_t key, int n) {
        const QymRunSide ab = ends_of(key);
        return ab.from == n ? ab.to : ab.from;
    };
    std::vector<QymRunEdge> runs;
    std::unordered_map<int64_t, size_t> run_of;  // an undirected border side -> its run
    for (const auto& ns : at_node) {
        qym_hear_at(cx, looked++);
        for (const int64_t key : ns.second) {
            if (run_of.count(key) != 0) continue;
            std::vector<int64_t> members{key};
            QymRunSide ends = ends_of(key);
            for (int d = 0; d < 2; ++d) {
                int& end = d == 0 ? ends.from : ends.to;
                int64_t came = key;
                while (passes(end) && members.size() <= sides.size()) {
                    const std::vector<int64_t>& two = at_node[end];
                    const int64_t next = two[0] == came ? two[1] : two[0];
                    if (run_of.count(next) != 0 || std::find(members.begin(), members.end(), next) != members.end())
                        break;
                    members.push_back(next);
                    end = far_end(next, end);
                    came = next;
                }
            }
            if (ends.from == ends.to) return TopoDS_Shape();
            BRepBuilderAPI_MakeEdge mk(vertex_at(ends.from), vertex_at(ends.to));
            if (!mk.IsDone()) return TopoDS_Shape();
            // THE EDGE TAKES THE TOLERANCE ITS VERTICES AND FACES HAVE. Triangles join into one flat face while their
            // corners lie on its plane to 1e-9 of the size of the part - on a part of 100 mm that is 1.1e-7, more than
            // the 1e-7 an edge is made with - and the check refused every edge standing off its face's plane by more
            // (798 edges and 398 faces of a 178 032-triangle mesh), to be repaired in 94 s.
            TopoDS_Edge edge = mk.Edge();
            bld.UpdateEdge(edge, tol);
            runs.push_back(QymRunEdge{edge, ends.from});
            for (const int64_t m : members) run_of[m] = runs.size() - 1;
        }
    }
    // the sides of a walk from the place `from` on laid as one wire of `fc`, each run of sides taken once
    const auto lay_wire = [&](TopoDS_Face& fc, const std::vector<QymRunSide>& own, const std::vector<size_t>& walk,
                              size_t from) {
        TopoDS_Wire wire;
        bld.MakeWire(wire);
        size_t last = runs.size();
        for (size_t k = from; k < walk.size(); ++k) {
            const QymRunSide& ab = own[walk[k]];
            const size_t r = run_of[side_key(ab.from, ab.to)];
            if (r == last) continue;
            const TopoDS_Edge& e = runs[r].edge;
            bld.Add(wire, runs[r].from == ab.from ? e : TopoDS::Edge(e.Reversed()));
            last = r;
        }
        wire.Closed(true);
        bld.Add(fc, wire);
    };
    // FACES: each border walked round into wires, starting where an edge starts, each run taken once
    std::unordered_map<int, TopoDS_Shell> shells;
    // the triangles of every face are its tessellation as they stand: a flat face bounded by straight edges meshes the
    // same at any deflection, and meshing 144 381 of them anew took 10 s of every operation
    std::unordered_map<int, std::vector<size_t>> tris_of;
    for (size_t t = 0; t < count; ++t) tris_of[face.root(static_cast<int>(t))].push_back(t);
    for (const auto& fb : border) {
        qym_hear_at(cx, looked++);
        const int f = fb.first;
        const std::vector<QymRunSide>& own_sides = fb.second;
        std::unordered_map<int, std::vector<size_t>> leaving;  // node -> this face's border sides leaving it
        for (size_t i = 0; i < own_sides.size(); ++i) leaving[own_sides[i].from].push_back(i);
        std::vector<char> used(own_sides.size(), 0);
        TopoDS_Face fc;
        const size_t first = static_cast<size_t>(f);
        bld.MakeFace(fc, new Geom_Plane(gp_Pnt(point(corner(first, 0))), gp_Dir(normal[first])), tol);
        for (int round = 0; round < 2; ++round) {
            for (size_t s0 = 0; s0 < own_sides.size(); ++s0) {
                // the first round starts only where an edge starts; the second takes whatever is left
                if (used[s0] != 0 || (round == 0 && passes(own_sides[s0].from))) continue;
                // A LOOP COMING BACK TO A NODE THE WALK STANDS ON IS A WIRE OF ITS OWN. Reported behaviour: the
                // outline of the foot of a handle touched the hole in it at one corner, both were laid as one wire, the
                // check called that one face of 20 645 not closed, and the repair of the whole body took 9 s.
                std::vector<size_t> walk;
                std::unordered_map<int, size_t> stands;  // node -> the place in the walk of the side leaving it
                size_t s = s0;
                for (size_t guard = 0; guard <= own_sides.size() && used[s] == 0; ++guard) {
                    qym_hear_at(cx, looked++);
                    used[s] = 1;
                    stands[own_sides[s].from] = walk.size();
                    walk.push_back(s);
                    const int here = own_sides[s].to;
                    if (const auto back = stands.find(here); back != stands.end()) {
                        const size_t from = back->second;
                        lay_wire(fc, own_sides, walk, from);
                        for (size_t k = from; k < walk.size(); ++k) stands.erase(own_sides[walk[k]].from);
                        walk.resize(from);
                    }
                    const auto it = leaving.find(here);
                    if (it == leaving.end()) break;
                    const auto next = std::find_if(it->second.begin(), it->second.end(),
                                                   [&](size_t cand) { return used[cand] == 0; });
                    if (next == it->second.end()) break;
                    s = *next;
                }
                if (!walk.empty()) lay_wire(fc, own_sides, walk, 0);
            }
        }
        const std::vector<size_t>& own = tris_of[f];
        std::unordered_map<int, int> local;
        std::vector<int> nodes;
        for (const size_t t : own) {
            qym_hear_at(cx, looked++);
            for (int k = 0; k < 3; ++k)
                if (local.emplace(corner(t, k), static_cast<int>(nodes.size()) + 1).second)
                    nodes.push_back(corner(t, k));
        }
        occ::handle<Poly_Triangulation> mesh =
            new Poly_Triangulation(static_cast<int>(nodes.size()), static_cast<int>(own.size()), false);
        for (size_t i = 0; i < nodes.size(); ++i) mesh->SetNode(static_cast<int>(i) + 1, gp_Pnt(point(nodes[i])));
        for (size_t i = 0; i < own.size(); ++i)
            mesh->SetTriangle(static_cast<int>(i) + 1, Poly_Triangle(local[corner(own[i], 0)], local[corner(own[i], 1)],
                                                                     local[corner(own[i], 2)]));
        bld.UpdateFace(fc, mesh);
        const int pc = piece.root(f);
        auto it = shells.find(pc);
        if (it == shells.end()) {
            TopoDS_Shell sh;
            bld.MakeShell(sh);
            it = shells.emplace(pc, sh).first;
        }
        bld.Add(it->second, fc);
    }
    TopoDS_Compound out;
    bld.MakeCompound(out);
    for (auto& ps : shells) {
        TopoDS_Shape made = ps.second;
        if (solids && closed[ps.first]) {
            ps.second.Closed(true);
            TopoDS_Solid solid;
            bld.MakeSolid(solid);
            bld.Add(solid, ps.second);
            if (volume[ps.first] < 0.0) solid.Reverse();  // wound inwards: turned, so the solid is the inside
            made = solid;
        }
        bld.Add(out, made);
    }
    return solids ? qym_alone_or_all(out) : TopoDS_Shape(out);
}

extern "C" {

QymStatus qym_build_from_mesh(const QymContext* cx, const QymFromMeshAsk* ask, QymShape** out) noexcept {
    return qym_guarded("from-mesh", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("from-mesh", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        if (!qym_slice_ok(ask->vertices) || !qym_slice_ok(ask->triangles))
            return qym_fault("from-mesh", "null list of vertices or triangles");
        std::vector<gp_Pnt> corners;
        corners.reserve(ask->vertices.len);
        for (const QymPoint3& p : qym_items(ask->vertices)) corners.push_back(qym_pnt(p));
        std::vector<QymTriangle> triangles(qym_items(ask->triangles).begin(), qym_items(ask->triangles).end());
        for (const QymTriangle& t : triangles)
            for (const uint32_t c : t.corners)
                if (c >= corners.size()) return qym_fault("from-mesh", "a triangle names a corner past the vertices");
        if (corners.size() < 3 || triangles.empty())
            return qym_refuse(QymReason::EmptyResult, "from-mesh", "no triangle");
        size_t dropped = 0;
        TopoDS_Shape made;
        const QymStatus shared = qym_guarded("from-mesh/shells", [&]() -> QymStatus {
            made = qym_mesh_shells(*cx, corners, triangles, QymMeshUse::Body, dropped);
            return qym_ok();
        });
        // a stop is no way that did not come through: the triangles are not sewn after it
        qym_hear(*cx);
        if (dropped == triangles.size()) return qym_refuse(QymReason::EmptyResult, "from-mesh", "no triangle has area");
        // where the shared edges do not come through, the separate triangles are sewn as before; the words of the first
        // way are kept for the refusal when the sewing fails too
        if (made.IsNull()) made = qym_mesh_sewn(*cx, corners, triangles);
        if (made.IsNull()) {
            const std::string first_way(shared.detail.text, shared.detail.len);
            return qym_refuse(QymReason::MeshNotSewn, "from-mesh",
                              qym_is_ok(shared) ? "the triangles did not sew into a shell" : first_way.c_str());
        }
        return qym_hand_out(qym_born(made), out, "from-mesh");
    });
}

}  // extern "C"
