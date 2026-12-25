// THE WALL INWARD OF A BODY BY ITS FACES THICKENED, and the check that a wall inward stands under its faces. Reads its
// body only and lands its result through the naming door (`qym_result`).

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepClass3d_SolidClassifier.hxx>
#include <BRepClass_FaceClassifier.hxx>
#include <BRepGProp.hxx>
#include <BRepOffsetAPI_MakePipe.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <Bnd_Box.hxx>
#include <GProp_GProps.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>
#include <gp_Circ.hxx>
#include <gp_Lin.hxx>

#include <array>
#include <cmath>
#include <optional>
#include <vector>

#include "blend_tools.hpp"
#include "collections.hpp"
#include "planes.hpp"
#include "shell.hpp"

namespace {

/// Where on each face, as shares of its parameter bounds both ways, the check of a wall looks under it: nine points,
/// a quarter in from every side of the bounds, clear of the corners where walls of faces beside it meet. A face cut
/// through by a copy run out of the body - the right wall of a housing 60 x 40 x 30 at 1 - has every one of them over
/// air. The same shares tell an edge straight at three points along it.
constexpr double LOOKS[] = {0.25, 0.5, 0.75};

/// How far under a face, as a share of the wall, the check looks for material: half the wall, as far from the face as
/// from the inner face, so a tolerance of either side does not move a point across it.
constexpr double LOOK_DEPTH = 0.5;

/// How far past the wall, as a share of it, the check looks for the cavity under some face: a wall that leaves none
/// - its faces' walls met across the body, a block of 10 walled 6, which the faces thickened fill but for slivers
/// where a lid stitched across a gap of 1e-3 to 1 stands off it - is no shell. A cavity thinner than this share of the
/// wall is not seen. At this share the 21 probes of the shell and the 37 of walls build, and that block is refused.
constexpr double LOOK_PAST = 0.05;

/// The tolerance a point is told inside a face or a body within, and an edge straight within: the join of the shell.
constexpr double LOOK_TOLERANCE = SHELL_JOIN_TOLERANCE;

/// How near the faces of a concave edge may fold onto one another - one plus the cosine between their normals - for
/// their offsets to be met sharp: the point they meet at stands the wall times sqrt(2 / opening) off the edge, a
/// thousand walls past it at this opening; below it the edge takes a rod. The concave edges of the housings of the
/// probes and of the recess in their bottom open at 1, a right angle.
constexpr double LEAST_OPENING = 2e-6;

/// How many squares of the wall along every edge of every face a wall inward may hold past its faces by the wall: the
/// corners where offsets meet sharp; an edge between two faces counts once for each, four squares of the wall. A wall
/// of 1 inward of a housing 60 x 40 x 30 holds 8006.8 mm^3 against a bound of 10680.3; a copy cut out by hand that came
/// out a sheet left 70075 of the body's 71893.
constexpr double EDGE_SQUARES = 2.0;

/// The face `face` thickened by the wall of `walls` along its normal into the body, as a solid, the stop of the call
/// heard (`qym_offset_ran`); null where the kernel builds none.
TopoDS_Shape thickened(const TopoDS_Face& face, const Walls& walls, BRepOffset_MakeOffset& mk) {
    qym_skin_offset_asked(mk, face, QymSkinAsk{walls.offset, SHELL_JOIN_TOLERANCE});
    if (!qym_offset_ran(mk, walls.stop) || !mk.IsDone() || mk.Shape().IsNull()) return TopoDS_Shape();
    return mk.Shape();
}

/// A round rod of `radius` along a curved `edge`: a pipe; null where the kernel builds none or builds a body with no
/// inside.
TopoDS_Shape rod_along(const TopoDS_Edge& edge, double radius) {
    try {
        OCC_CATCH_SIGNALS
        const BRepAdaptor_Curve curve(edge);
        gp_Pnt start;
        gp_Vec along;
        curve.D1(curve.FirstParameter(), start, along);
        if (along.Magnitude() <= QYM_SHORTEST_EDGE) return TopoDS_Shape();
        const TopoDS_Edge ring = BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(start, gp_Dir(along)), radius));
        const TopoDS_Face section = BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(ring).Wire());
        BRepOffsetAPI_MakePipe pipe(BRepBuilderAPI_MakeWire(edge).Wire(), section);
        pipe.Build();
        if (!pipe.IsDone()) return TopoDS_Shape();
        GProp_GProps mass;
        BRepGProp::VolumeProperties(pipe.Shape(), mass);
        if (mass.Mass() <= 0.0 || !BRepCheck_Analyzer(pipe.Shape()).IsValid()) return TopoDS_Shape();
        return pipe.Shape();
    } catch (Standard_Failure const&) {
        return TopoDS_Shape();
    }
}

/// A straight edge between two plane faces: where it starts, where it runs, and the normals of its faces out of the
/// body.
struct FlatEdge {
    gp_Pnt start;
    gp_Vec chord;
    TopoDS_Shape first;
    gp_Dir first_out;
    TopoDS_Shape second;
    gp_Dir second_out;
};

/// Whether `edge` runs straight: three points along it on the line of its ends, and where it starts and runs.
struct Straight {
    gp_Pnt start;
    gp_Vec chord;
};

/// `edge` as a straight edge; none where it bends or is shorter than an edge.
std::optional<Straight> straight(const TopoDS_Edge& edge) {
    const BRepAdaptor_Curve curve(edge);
    const double t0 = curve.FirstParameter();
    const double t1 = curve.LastParameter();
    const gp_Pnt start = curve.Value(t0);
    const gp_Vec chord(start, curve.Value(t1));
    if (chord.Magnitude() <= QYM_SHORTEST_EDGE) return std::nullopt;
    const gp_Lin line(start, gp_Dir(chord));
    for (const double share : LOOKS)
        if (line.Distance(curve.Value(t0 + share * (t1 - t0))) > LOOK_TOLERANCE) return std::nullopt;
    return Straight{start, chord};
}

/// `edge` between the plane faces `first` and `second` as a flat edge; none where it bends or a face is no plane: a
/// cylinder along its ruling keeps its normal too, but its offset is no plane, and such an edge takes the rod.
std::optional<FlatEdge> flat_edge(const TopoDS_Edge& edge, const TopoDS_Face& first, const TopoDS_Face& second) {
    const std::optional<Straight> line = straight(edge);
    const std::optional<gp_Dir> first_out = qym_plane_out(first);
    const std::optional<gp_Dir> second_out = qym_plane_out(second);
    if (!line || !first_out || !second_out) return std::nullopt;
    return FlatEdge{line->start, line->chord, first, *first_out, second, *second_out};
}

/// THE GAP OF A STRAIGHT CONCAVE EDGE between plane faces, filled as the offsets meet sharp: in section the
/// four-sided piece between the ends of the slabs of the two faces and the point their offset planes cross at, run
/// along the edge. Its sides lie on the ends and the far faces of the two slabs, so the union meets it face to face;
/// the inner corner it leaves is the sharp one the thick solid and the wall by hand leave. Null where the faces fold
/// onto one another.
TopoDS_Shape sharp_gap_along(const FlatEdge& flat, double wall) {
    const double opening = 1.0 + flat.first_out.Dot(flat.second_out);
    if (opening <= LEAST_OPENING) return TopoDS_Shape();
    const gp_Vec into_first = gp_Vec(flat.first_out) * -wall;
    const gp_Vec into_second = gp_Vec(flat.second_out) * -wall;
    const gp_Vec crossing = (into_first + into_second) / opening;
    const TopoDS_Wire rim = BRepBuilderAPI_MakePolygon(flat.start, flat.start.Translated(into_first),
                                                       flat.start.Translated(crossing),
                                                       flat.start.Translated(into_second), true)
                                .Wire();
    const TopoDS_Face section = BRepBuilderAPI_MakeFace(rim, true);
    return BRepPrimAPI_MakePrism(section, flat.chord).Shape();
}

/// A face at a corner with its normal out of the body.
struct CornerFace {
    TopoDS_Shape face;
    gp_Dir out;
};

/// The faces the flat edges `around` a corner join, each once; none unless they are three.
std::optional<std::array<gp_Dir, 3>> corner_normals(const std::vector<FlatEdge>& around) {
    std::vector<CornerFace> faces;
    const auto add = [&faces](const TopoDS_Shape& face, const gp_Dir& out) {
        for (const CornerFace& seen : faces)
            if (seen.face.IsSame(face)) return;
        faces.push_back(CornerFace{face, out});
    };
    for (const FlatEdge& flat : around) {
        add(flat.first, flat.first_out);
        add(flat.second, flat.second_out);
    }
    if (faces.size() != 3) return std::nullopt;
    return std::array<gp_Dir, 3>{faces[0].out, faces[1].out, faces[2].out};
}

/// THE GAP AT A CORNER WHERE THREE FACES MEET CONCAVELY - the inside corner of a pocket - filled as the offsets meet
/// sharp: the box between the corner and the point the three offset planes cross at, its sides on the ends of the
/// gaps of the three edges. Null where the three faces do not stand clear of one another.
TopoDS_Shape sharp_corner_at(const gp_Pnt& corner, const std::array<gp_Dir, 3>& out, double wall) {
    std::array<gp_Vec, 3> sides;
    for (size_t i = 0; i < 3; ++i) {
        const gp_Vec across = gp_Vec(out[(i + 1) % 3]).Crossed(gp_Vec(out[(i + 2) % 3]));
        const double reach = gp_Vec(out[i]).Dot(across);
        if (std::abs(reach) <= LEAST_OPENING) return TopoDS_Shape();
        sides[i] = across * (-wall / reach);
    }
    const TopoDS_Wire rim = BRepBuilderAPI_MakePolygon(corner, corner.Translated(sides[0]),
                                                       corner.Translated(sides[0] + sides[1]),
                                                       corner.Translated(sides[1]), true)
                                .Wire();
    return BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(rim, true).Face(), sides[2]).Shape();
}

/// The concave edges of `walls` between two closed faces.
std::vector<TopoDS_Edge> concave_edges(const Walls& walls, const QymShapeAncestors& faces_of) {
    std::vector<TopoDS_Edge> out;
    for (int i = 1; i <= faces_of.Extent(); ++i) {
        const QymShapeList& two = faces_of(i);
        if (two.Extent() != 2 || qym_listed(walls.open, two.First()) || qym_listed(walls.open, two.Last())) continue;
        const TopoDS_Edge edge = TopoDS::Edge(faces_of.FindKey(i));
        if (qym_lean_of_edge(edge, faces_of) == QymLean::Concave) out.push_back(edge);
    }
    return out;
}

/// THE FILLERS OF THE GAPS the slabs leave at the concave edges and corners of `walls`: a straight edge between flat
/// faces and a corner of three of them sharp, a curved edge a rod of the wall; none where a rod is not built.
std::optional<QymShapeList> gap_fillers(const Walls& walls, const QymShapeAncestors& faces_of, double wall) {
    QymShapeList out;
    QymShapeMap<FlatEdge> flats;
    for (const TopoDS_Edge& edge : concave_edges(walls, faces_of)) {
        const QymShapeList& two = faces_of.FindFromKey(edge);
        const std::optional<FlatEdge> flat = flat_edge(edge, TopoDS::Face(two.First()), TopoDS::Face(two.Last()));
        const TopoDS_Shape filler = flat ? sharp_gap_along(*flat, wall) : TopoDS_Shape();
        if (!filler.IsNull()) {
            flats.Bind(edge, *flat);
            out.Append(filler);
            continue;
        }
        const TopoDS_Shape rod = rod_along(edge, wall);
        if (rod.IsNull()) return std::nullopt;
        out.Append(rod);
    }
    // a corner whose three edges are all filled sharp
    QymShapeAncestors edges_of;
    TopExp::MapShapesAndUniqueAncestors(walls.body.shape, TopAbs_VERTEX, TopAbs_EDGE, edges_of);
    for (int i = 1; i <= edges_of.Extent(); ++i) {
        std::vector<FlatEdge> around;
        for (QymShapeList::Iterator it(edges_of(i)); it.More(); it.Next())
            if (const FlatEdge* flat = flats.Seek(it.Value())) around.push_back(*flat);
        if (around.size() != 3 || edges_of(i).Extent() != 3) continue;
        const std::optional<std::array<gp_Dir, 3>> out_of = corner_normals(around);
        if (!out_of) continue;
        const TopoDS_Shape corner = sharp_corner_at(BRep_Tool::Pnt(TopoDS::Vertex(edges_of.FindKey(i))), *out_of, wall);
        if (!corner.IsNull()) out.Append(corner);
    }
    return out;
}

/// A straight edge of a plane closed face on an open face: where the edge starts, how it runs, the way into the closed
/// face across it and the closed face's normal out of the body.
struct OpenRim {
    gp_Pnt start;
    gp_Vec chord;
    gp_Vec into;
    gp_Dir out;
};

/// `edge` between the closed `face` and an open face as an open rim; none where the edge bends, the face is no plane,
/// or the body does not go on past it under the face (`inside` classifies against the body) - an open face standing
/// square to the closed one ends its wall where the face ends.
std::optional<OpenRim> open_rim(BRepClass3d_SolidClassifier& inside, const TopoDS_Edge& edge, const TopoDS_Face& face,
                                double wall) {
    const std::optional<Straight> line = straight(edge);
    const std::optional<gp_Dir> out = qym_plane_out(face);
    if (!line || !out) return std::nullopt;
    const std::optional<gp_Vec> into = qym_into_by_wire(face, edge, gp_Vec(*out), gp_Dir(line->chord));
    if (!into) return std::nullopt;
    const gp_Vec down = (*into + gp_Vec(*out)) * -(LOOK_DEPTH * wall);
    inside.Perform(line->start.Translated(line->chord * 0.5 + down), LOOK_TOLERANCE);
    if (inside.State() != TopAbs_IN) return std::nullopt;
    return OpenRim{line->start, line->chord, *into, *out};
}

/// THE WALL UNDER A FLAT CLOSED FACE RUN ON PAST ITS RIM UP TO THE OPEN FACE BEYOND IT, as the thick solid and the
/// wall by hand run it: the face carried on in its plane past the rim by `reach`, thickened by the wall, kept within
/// the body, and only the piece of it at the rim - a strip carried on that comes back into the body farther off is no
/// wall of this face. Null where nothing of it stands at the rim.
TopoDS_Shape run_on_past(const QymContext& cx, const Walls& walls, const OpenRim& rim, double reach) {
    const double wall = std::abs(walls.offset);
    const gp_Vec beyond = rim.into * -reach;
    const TopoDS_Wire outline =
        BRepBuilderAPI_MakePolygon(rim.start, rim.start.Translated(rim.chord),
                                   rim.start.Translated(rim.chord + beyond), rim.start.Translated(beyond), true)
            .Wire();
    const TopoDS_Shape strip =
        BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(outline, true).Face(), gp_Vec(rim.out) * -wall).Shape();
    BRepAlgoAPI_Common kept;
    if (!qym_boolean(kept, cx, walls.body.shape, strip, QymGaps::Welded)) return TopoDS_Shape();
    const gp_Pnt at_rim = rim.start.Translated(rim.chord * 0.5 + (rim.into + gp_Vec(rim.out)) * -(LOOK_DEPTH * wall));
    for (TopExp_Explorer ex(kept.Shape(), TopAbs_SOLID); ex.More(); ex.Next())
        if (BRepClass3d_SolidClassifier(ex.Current(), at_rim, LOOK_TOLERANCE).State() == TopAbs_IN) return ex.Current();
    return TopoDS_Shape();
}

/// The walls under the plane closed faces of `walls` run on past their straight rims on the open faces.
QymShapeList run_on_to_the_opening(const QymContext& cx, const Walls& walls, const QymShapeAncestors& faces_of) {
    QymShapeList out;
    Bnd_Box box;
    BRepBndLib::Add(walls.body.shape, box);
    const double reach = std::sqrt(box.SquareExtent());
    BRepClass3d_SolidClassifier inside(walls.body.shape);
    for (int i = 1; i <= faces_of.Extent(); ++i) {
        const QymShapeList& two = faces_of(i);
        if (two.Extent() != 2) continue;
        const bool first_open = qym_listed(walls.open, two.First());
        if (first_open == qym_listed(walls.open, two.Last())) continue;
        const TopoDS_Face closed = TopoDS::Face(first_open ? two.Last() : two.First());
        const std::optional<OpenRim> rim =
            open_rim(inside, TopoDS::Edge(faces_of.FindKey(i)), closed, std::abs(walls.offset));
        if (!rim) continue;
        const TopoDS_Shape piece = run_on_past(cx, walls, *rim, reach);
        if (!piece.IsNull()) out.Append(piece);
    }
    return out;
}

/// A point of a face the check looks under, with the normal of the face out of the body there.
struct Look {
    gp_Pnt at;
    gp_Vec out;
};

/// The points of `face` the check looks under: the shares `LOOKS` of its parameter bounds that fall inside it.
std::vector<Look> looks_on(const TopoDS_Face& face) {
    std::vector<Look> out;
    double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
    BRepTools::UVBounds(face, u0, u1, v0, v1);
    for (const double su : LOOKS)
        for (const double sv : LOOKS) {
            const double u = u0 + su * (u1 - u0);
            const double v = v0 + sv * (v1 - v0);
            if (BRepClass_FaceClassifier(face, gp_Pnt2d(u, v), LOOK_TOLERANCE).State() != TopAbs_IN) continue;
            const QymFaceMiddle at = qym_face_at(face, u, v);
            if (at.has_normal()) out.push_back(Look{at.point, at.normal});
        }
    return out;
}

/// The wall of [`qym_slab_walls`], a fault of the kernel let through to its guard.
std::unique_ptr<QymShape> slab_walls(const QymContext& cx, const Walls& walls, const QymResultSpec& spec) {
    const double wall = std::abs(walls.offset);
    // every closed face thickened, each kept with its offset for the faces of the wall it generates
    std::vector<std::unique_ptr<BRepOffset_MakeOffset>> offsets;
    std::vector<TopoDS_Shape> closed;
    QymShapeList slabs;
    for (TopExp_Explorer ex(walls.body.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        if (qym_listed(walls.open, ex.Current())) continue;
        offsets.push_back(std::make_unique<BRepOffset_MakeOffset>());
        const TopoDS_Shape slab = thickened(TopoDS::Face(ex.Current()), walls, *offsets.back());
        if (slab.IsNull()) return nullptr;
        closed.push_back(ex.Current());
        slabs.Append(slab);
    }
    if (slabs.IsEmpty()) return nullptr;
    QymShapeAncestors faces_of;
    TopExp::MapShapesAndAncestors(walls.body.shape, TopAbs_EDGE, TopAbs_FACE, faces_of);
    const std::optional<QymShapeList> fillers = gap_fillers(walls, faces_of, wall);
    if (!fillers) return nullptr;
    QymShapeList first;
    first.Append(slabs.First());
    QymShapeList rest = slabs;
    rest.RemoveFirst();
    QymShapeList filled = *fillers;
    rest.Append(filled);
    QymShapeList run_on = run_on_to_the_opening(cx, walls, faces_of);
    rest.Append(run_on);
    BRepAlgoAPI_Fuse all;
    if (!qym_boolean_many(all, cx, first, rest, QymGaps::Welded)) return nullptr;
    BRepAlgoAPI_Common common;
    if (!qym_boolean(common, cx, walls.body.shape, all.Shape(), QymGaps::Welded)) return nullptr;
    // each closed face generates the far face of its slab, as the union and the common left it
    QymWallHistory history(common);
    QymBuilderHistory joined(all);
    QymBuilderHistory kept(common);
    QymChainHistory through(joined, kept);
    for (size_t k = 0; k < closed.size(); ++k) {
        const BRepAlgo_Image& images = offsets[k]->OffsetFacesFromShapes();
        if (!images.HasImage(closed[k])) continue;
        for (QymShapeList::Iterator far_off(images.Image(closed[k])); far_off.More(); far_off.Next()) {
            QymShapeList faces;
            const QymShapeList pieces = through.Middle(far_off.Value());
            for (QymShapeList::Iterator piece(pieces); piece.More(); piece.Next()) through.Then(piece.Value(), faces);
            for (QymShapeList::Iterator face(faces); face.More(); face.Next()) history.Born(closed[k], face.Value());
        }
    }
    QymResultSpec merged = spec;
    merged.unify = QymUnify::Merge;
    std::unique_ptr<QymShape> made = qym_result(history, common.Shape(), merged);
    if (!made || !qym_sound(made->shape, walls.lanes)) return nullptr;
    return made;
}

/// The check of [`qym_holds_its_walls`] of a wall inward, a fault of the kernel let through to its guard.
bool holds(const Walls& walls, const QymWallMade& made) {
    const double wall = std::abs(walls.offset);
    BRepClass3d_SolidClassifier in_body(walls.body.shape);
    BRepClass3d_SolidClassifier in_wall(made.shape.shape);
    const auto state = [](BRepClass3d_SolidClassifier& in, const gp_Pnt& p) {
        in.Perform(p, LOOK_TOLERANCE);
        return in.State();
    };
    double faces = 0.0;
    bool hollow = false;
    for (TopExp_Explorer ex(walls.body.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        if (qym_listed(walls.open, ex.Current())) continue;
        GProp_GProps area;
        BRepGProp::SurfaceProperties(ex.Current(), area);
        faces += area.Mass();
        for (const Look& look : looks_on(TopoDS::Face(ex.Current()))) {
            // a point under the face out of the body - a rib thinner than the wall - is wall nowhere
            const gp_Pnt under = look.at.Translated(look.out * (-LOOK_DEPTH * wall));
            if (state(in_body, under) != TopAbs_IN) continue;
            if (state(in_wall, under) != TopAbs_IN) return false;
            // just past the wall: the cavity, where the walls of the faces across have not met it
            const gp_Pnt past = look.at.Translated(look.out * (-(1.0 + LOOK_PAST) * wall));
            if (!hollow) hollow = state(in_body, past) == TopAbs_IN && state(in_wall, past) == TopAbs_OUT;
        }
    }
    if (!hollow) return false;
    GProp_GProps edges;
    BRepGProp::LinearProperties(walls.body.shape, edges);
    const double most = faces * wall + EDGE_SQUARES * wall * wall * edges.Mass();
    return made.volume <= most;
}

}  // namespace

std::unique_ptr<QymShape> qym_slab_walls(const QymContext& cx, const Walls& walls, const QymResultSpec& spec) {
    if (walls.offset >= 0.0) return nullptr;
    try {
        OCC_CATCH_SIGNALS
        return slab_walls(cx, walls, spec);
    } catch (Standard_Failure const&) {
        return nullptr;
    }
}

bool qym_holds_its_walls(const Walls& walls, const QymWallMade& made) {
    if (walls.offset >= 0.0) return true;
    try {
        OCC_CATCH_SIGNALS
        return holds(walls, made);
    } catch (Standard_Failure const&) {
        return false;
    }
}
