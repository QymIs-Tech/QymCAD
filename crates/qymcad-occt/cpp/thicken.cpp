// THE THICKENING OF A FACE: a face of a body, or a sheet, made a plate of the thickness asked - of a face, whole or one
// for each sheet of it seen from a plane -, its faces labelled by their recipe, and joined into the part it was taken
// from when asked. The one job owned here: `qym_build_thicken`.

#include <BOPTools_AlgoTools.hxx>
#include <BOPTools_AlgoTools3D.hxx>
#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Defeaturing.hxx>
#include <BRepLib.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepAlgoAPI_Splitter.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepClass3d_SolidClassifier.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRepGProp.hxx>
#include <BRepOffsetAPI_MakeOffsetShape.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRepOffset_MakeOffset.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepTools.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <HLRAppli_ReflectLines.hxx>
#include <IntCurvesFace_ShapeIntersector.hxx>
#include <IntTools_Context.hxx>
#include <Precision.hxx>
#include <ShapeBuild_ReShape.hxx>
#include <ShapeExtend.hxx>
#include <ShapeFix_ShapeTolerance.hxx>
#include <ShapeFix_Solid.hxx>
#include <ShapeUpgrade_ShapeDivideClosed.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopLoc_Location.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shell.hxx>
#include <gp_Cylinder.hxx>
#include <gp_Lin.hxx>

#include <algorithm>
#include <cmath>
#include <memory>
#include <optional>
#include <set>
#include <vector>

#include "build.hpp"
#include "planes.hpp"
#include "common.hpp"
#include "shell.hpp"


#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include "collections.hpp"

/// The tolerance the offset of a thickened face is built within.
constexpr double THICKEN_TOLERANCE = 1.0e-4;

/// THE WALLS A FACE IS PARTED BY: the outline of the face and the shade of its nearer sheets cut it along edges no
/// recipe named, and a wall raised on one is `ThickenWall` after the face. The number holds two such walls of one layer
/// apart while it is built and is no part of their names: like the pieces of any face, they are named by what stands
/// beside them.
struct OutlineWalls {
    /// The label of the face; no wall is numbered after one with no name.
    QymLabel face;
    uint32_t next;
    /// The edges a column cut the sheets along, each with the label of the side of the column it lies on: the wall
    /// raised on one is that side, by the name the side has where the column itself cuts the layer.
    QymShapeMap<QymLabel> cut;
};

/// THE LABELS OF A THICKENED PLATE, by its recipe: `from` (the faces it was raised from, in `source`) keeps each its
/// label, the face each generates is `Thickened` after it, and the wall an edge sweeps is `ThickenWall` after the
/// edge. On the thickening of a SHEET the offset reports no wall at all (measured: `Generated` and `Modified` empty
/// for 4 boundary edges of 4); a wall touches its face exactly along its own edge, which stays in the result, so it is
/// found by that adjacency - topology, not a coordinate. A wall of an edge with no name is numbered by `outline`.
static void label_plate(QymShape& q, const QymShape& source, const TopoDS_Shape& from, QymHistory& made,
                        OutlineWalls* outline) {
    for (TopExp_Explorer ex(from, TopAbs_FACE); ex.More(); ex.Next()) {
        const QymLabel own = qym_label_of(source.faces, ex.Current());
        if (own.kind != QymLabelKind::Named) continue;
        if (!q.faces.IsBound(ex.Current())) q.faces.Bind(ex.Current(), own);
        for (QymShapeList::Iterator it(made.Generated(ex.Current())); it.More(); it.Next())
            if (it.Value().ShapeType() == TopAbs_FACE && !q.faces.IsBound(it.Value()))
                q.faces.Bind(it.Value(), qym_role_after(QymFaceRole::Thickened, 0, 0, own.name));
    }
    QymShapeAncestors e2f;
    TopExp::MapShapesAndAncestors(q.shape, TopAbs_EDGE, TopAbs_FACE, e2f);
    for (TopExp_Explorer ex(from, TopAbs_EDGE); ex.More(); ex.Next()) {
        const QymLabel edge = qym_label_of(source.edges, ex.Current());
        const QymLabel* side = outline == nullptr ? nullptr : outline->cut.Seek(ex.Current());
        const bool named = side != nullptr || edge.kind == QymLabelKind::Named;
        if (!named && (outline == nullptr || outline->face.kind != QymLabelKind::Named)) continue;
        const QymLabel wall = side != nullptr ? *side
                              : named         ? qym_role_after(QymFaceRole::ThickenWall, 0, 0, edge.name)
                                      : qym_role_after(QymFaceRole::ThickenWall, outline->next, 0, outline->face.name);
        bool raised = false;
        const auto bind = [&](const TopoDS_Shape& face) {
            if (face.ShapeType() != TopAbs_FACE || q.faces.IsBound(face)) return;
            q.faces.Bind(face, wall);
            raised = true;
        };
        for (QymShapeList::Iterator it(made.Generated(ex.Current())); it.More(); it.Next()) bind(it.Value());
        const int at = e2f.FindIndex(ex.Current());
        if (at >= 1)
            for (QymShapeList::Iterator it(e2f.FindFromIndex(at)); it.More(); it.Next()) bind(it.Value());
        if (raised && !named) ++outline->next;
    }
}

/// The history of a thickening by offset, asked of the offset itself.
struct OffsetMade : QymHistory {
    explicit OffsetMade(BRepOffset_MakeOffset& m) : mk(m) {}
    const QymShapeList& Modified(const TopoDS_Shape& s) override { return mk.Modified(s); }
    const QymShapeList& Generated(const TopoDS_Shape& s) override { return mk.Generated(s); }
    bool Removed(const TopoDS_Shape& s) override { return mk.IsDeleted(s); }
    BRepOffset_MakeOffset& mk;
};

void qym_skin_offset_asked(BRepOffset_MakeOffset& mk, const TopoDS_Shape& from, const QymSkinAsk& ask) {
    mk.Initialize(from, ask.by, ask.tolerance, BRepOffset_Skin, false, false, GeomAbs_Arc, true);
}

/// THE PLATE of `from` (a face of `source`, or the whole of a sheet) offset by `thickness` into a closed solid: the
/// face, its offset copy and the sides, not a lone second surface.
static std::unique_ptr<QymShape> offset_plate(const QymShape& source, const TopoDS_Shape& from, double thickness,
                                              OutlineWalls* outline) {
    BRepOffset_MakeOffset mk;
    qym_skin_offset_asked(mk, from, QymSkinAsk{thickness, THICKEN_TOLERANCE});
    mk.MakeOffsetShape();
    if (!mk.IsDone() || mk.Shape().IsNull()) return nullptr;
    OffsetMade history(mk);
    return qym_born(mk.Shape(), [&](QymShape& q, QymCounters&) { label_plate(q, source, from, history, outline); });
}

/// A FLAT FACE IS THICKENED BY A PRISM along its normal: the walls are the surfaces the prism sweeps (a plane from a
/// line, a cylinder from a circle), the same the part's own walls stand on, so they merge with them. The offset of the
/// face made its walls anew, and the top of a cylinder thickened 3 kept a seam where the top had been.
static std::unique_ptr<QymShape> prism_plate(const QymShape& source, const TopoDS_Face& face, double thickness,
                                             OutlineWalls* outline) {
    const std::optional<gp_Dir> n = qym_plane_out(face);
    if (!n) return nullptr;
    BRepPrimAPI_MakePrism prism(face, gp_Vec(*n) * thickness);
    prism.Build();
    if (!prism.IsDone() || prism.Shape().IsNull()) return nullptr;
    QymBuilderHistory history(prism);
    return qym_born(prism.Shape(), [&](QymShape& q, QymCounters&) {
        const QymLabel own = qym_label_of(source.faces, face);
        if (own.kind == QymLabelKind::Named) {
            q.faces.Bind(prism.FirstShape(), own);
            q.faces.Bind(prism.LastShape(), qym_role_after(QymFaceRole::Thickened, 0, 0, own.name));
        }
        label_plate(q, source, face, history, outline);
    });
}

/// The plate of one connected sheet, a face or some that meet: a flat face by the prism, any other by the offset.
static std::unique_ptr<QymShape> sheet_plate(const QymShape& laid, const TopoDS_Shape& sheet, double thickness,
                                             OutlineWalls* outline) {
    QymShapeIndex faces;
    TopExp::MapShapes(sheet, TopAbs_FACE, faces);
    if (faces.Extent() == 1) {
        if (auto flat = prism_plate(laid, TopoDS::Face(faces(1)), thickness, outline)) return flat;
        return offset_plate(laid, faces(1), thickness, outline);
    }
    BRep_Builder builder;
    TopoDS_Shell shell;
    builder.MakeShell(shell);
    for (int k = 1; k <= faces.Extent(); ++k) builder.Add(shell, faces(k));
    return offset_plate(laid, shell, thickness, outline);
}

/// Which way a piece of a face looks along a direction: its normal at a point inside it. A piece cut along the outline
/// looks one way all over.
static std::optional<bool> looks_along(const TopoDS_Face& piece, const gp_Dir& along,
                                       const occ::handle<IntTools_Context>& context) {
    gp_Pnt at;
    gp_Pnt2d uv;
    gp_Dir normal;
    if (BOPTools_AlgoTools3D::PointInFace(piece, at, uv, context) != 0) return std::nullopt;
    if (!BOPTools_AlgoTools3D::GetNormalToSurface(BRep_Tool::Surface(piece), uv.X(), uv.Y(), normal))
        return std::nullopt;
    if (piece.Orientation() == TopAbs_REVERSED) normal.Reverse();
    return normal.Dot(along) >= 0.0;
}

/// The connected sheets of the faces of `faces`, those that share an edge together, added to `sheets`.
static void add_connected(const TopoDS_Shape& faces, std::vector<TopoDS_Shape>& sheets) {
    NCollection_List<TopoDS_Shape> blocks;
    BOPTools_AlgoTools::MakeConnexityBlocks(faces, TopAbs_EDGE, TopAbs_FACE, blocks);
    for (NCollection_List<TopoDS_Shape>::Iterator it(blocks); it.More(); it.Next()) sheets.push_back(it.Value());
}

/// THE OUTLINE OF A FACE seen along `along`: where it turns from looking one way to looking the other, the parts a fold
/// of the face hides among them, for they divide it as well. No edge where it looks one way all over.
static TopoDS_Compound outline_of(const TopoDS_Face& face, const gp_Dir& along) {
    const gp_Ax2 look(gp::Origin(), along);
    const gp_Dir& up = look.YDirection();
    HLRAppli_ReflectLines lines(face);
    lines.SetAxes(along.X(), along.Y(), along.Z(), 0.0, 0.0, 0.0, up.X(), up.Y(), up.Z());
    lines.Perform();
    BRep_Builder builder;
    TopoDS_Compound outline;
    builder.MakeCompound(outline);
    for (const bool seen : {true, false}) {
        const TopoDS_Shape part = lines.GetCompoundOf3dEdges(HLRBRep_OutLine, seen, true);
        if (part.IsNull()) continue;
        for (TopExp_Explorer ex(part, TopAbs_EDGE); ex.More(); ex.Next()) builder.Add(outline, ex.Current());
    }
    // on a free form the lines are laid through points and stray from the face between them (0.00026 mm on a waisted
    // loft of 6 at the waist) while they claim 1e-7: a line is held to the face by the tolerance it truly has, or it
    // crosses the face in points and divides nothing
    BRepLib::SameParameter(outline, Precision::Confusion(), true);
    return outline;
}

/// The edges of `from` keep in `laid` the labels they have in `named` on what `algo` left of them, for the walls they
/// sweep.
template <class Algo>
static void edges_kept(QymShape& laid, const QymShape& named, const TopoDS_Shape& from, Algo& algo) {
    for (TopExp_Explorer ex(from, TopAbs_EDGE); ex.More(); ex.Next()) {
        const QymLabel own = qym_label_of(named.edges, ex.Current());
        for (QymShapeList::Iterator it(algo.Modified(ex.Current())); it.More(); it.Next())
            if (!laid.edges.IsBound(it.Value())) laid.edges.Bind(it.Value(), own);
        if (!laid.edges.IsBound(ex.Current())) laid.edges.Bind(ex.Current(), own);
    }
}

/// Where a face is looked at from: a point of the plane and the direction of the look, both ways from the plane.
struct LookedFrom {
    gp_Pnt at;
    gp_Dir along;
    /// Longer than the face and its way to the plane.
    double reach;

    /// How far along the look a point stands from the plane, below zero behind it.
    double height(const gp_Pnt& p) const { return gp_Vec(at, p).Dot(gp_Vec(along)); }
};

/// How many places a piece of a sheet is tried at along each way of its surface, to find what hides it and what it
/// hides: a round of 180 deg is tried every 7.5 deg, 3.75 deg from its outline at the nearest.
constexpr int SHADE_PLACES = 24;

/// Two sheets closer than this along the look meet there and hide nothing of each other, mm.
constexpr double SHADE_GAP = 1.0e-4;

/// A piece narrower than this, twice its area over its perimeter, is what a boolean along a shared outline leaves, mm.
constexpr double SLIVER_WIDTH = 1.0e-3;

/// The sheets of a face, each looking one way, and the crossings of each with a line.
struct Sheets {
    std::vector<TopoDS_Shape> shapes;
    std::vector<std::unique_ptr<IntCurvesFace_ShapeIntersector>> crossed;

    void add(const TopoDS_Shape& sheet) {
        shapes.push_back(sheet);
        crossed.push_back(std::make_unique<IntCurvesFace_ShapeIntersector>());
        crossed.back()->Load(sheet, Precision::Confusion());
    }
};

/// Which part of the look a sheet hides: what is past it on its own side of the plane, or, where it stands nearer to
/// the plane than a sheet on the other side of it, all along the look.
enum class ShadeWay { Ahead, Behind, Both };

/// The solids the faces of `sheet` sweep along the look, `way` of them.
static void add_shade(QymShapeList& solids, const TopoDS_Shape& sheet, const LookedFrom& look, ShadeWay way) {
    const gp_Vec run = gp_Vec(look.along) * look.reach;
    for (TopExp_Explorer ex(sheet, TopAbs_FACE); ex.More(); ex.Next()) {
        TopoDS_Shape base = ex.Current();
        gp_Vec push = way == ShadeWay::Behind ? -run : run;
        if (way == ShadeWay::Both) {
            gp_Trsf back;
            back.SetTranslation(-run);
            base.Move(TopLoc_Location(back));
            push = run * 2.0;
        }
        BRepPrimAPI_MakePrism prism(base, push);
        if (prism.IsDone() && !prism.Shape().IsNull()) solids.Append(prism.Shape());
    }
}

/// Every place the faces of `sheet` are tried at ([`SHADE_PLACES`]) given to `each`.
template <typename Each>
static void tried_over(const TopoDS_Shape& sheet, const occ::handle<IntTools_Context>& context, Each each) {
    for (TopExp_Explorer ex(sheet, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face& face = TopoDS::Face(ex.Current());
        const BRepAdaptor_Surface surface(face);
        double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
        BRepTools::UVBounds(face, u0, u1, v0, v1);
        for (int place = 0; place < SHADE_PLACES * SHADE_PLACES; ++place) {
            const double u = u0 + (u1 - u0) * (place % SHADE_PLACES + 0.5) / SHADE_PLACES;
            const double v = v0 + (v1 - v0) * (place / SHADE_PLACES + 0.5) / SHADE_PLACES;
            if (context->IsPointInFace(face, gp_Pnt2d(u, v))) each(surface.Value(u, v));
        }
    }
}

/// WHAT HIDES THE SHEET `index` of `sheets` from the plane it is looked at from, as the solids behind the sheets nearer
/// to it; none where nothing does. It is tried at places all over it, and over and under places all over every other
/// sheet, so one far smaller than it is met too: at each the sheet nearest to the plane is the one seen, and of two as
/// near on the two sides of the plane the one along the look. What is seen of it is never told by the places - a slot
/// may stand between them - but by the cut. A sheet that passes over itself (a helicoid looked at along its axis) is
/// not hidden by itself.
static QymShapeList shade_of(const Sheets& sheets, size_t index, const LookedFrom& look,
                             const occ::handle<IntTools_Context>& context) {
    std::vector<std::set<ShadeWay>> ways(sheets.shapes.size());
    const auto line_at = [&](const gp_Pnt& place) {
        return gp_Lin(place.Translated(gp_Vec(look.along) * -look.height(place)), look.along);
    };
    const auto try_at = [&](size_t other, const gp_Lin& line, double height) {
        IntCurvesFace_ShapeIntersector& crossed = *sheets.crossed[other];
        crossed.Perform(line, -look.reach, look.reach);
        for (int k = 1; crossed.IsDone() && k <= crossed.NbPnt(); ++k) {
            const double met = crossed.WParameter(k);
            const double nearer = std::abs(height) - std::abs(met);
            const bool across = met * height < 0.0;
            if (nearer < SHADE_GAP && !(across && std::abs(nearer) <= SHADE_GAP && met > 0.0)) continue;
            ways[other].insert(across ? ShadeWay::Both : met > 0.0 ? ShadeWay::Ahead : ShadeWay::Behind);
        }
    };
    tried_over(sheets.shapes[index], context, [&](const gp_Pnt& place) {
        for (size_t other = 0; other < sheets.shapes.size(); ++other)
            if (other != index) try_at(other, line_at(place), look.height(place));
    });
    for (size_t other = 0; other < sheets.shapes.size(); ++other) {
        if (other == index) continue;
        // over the places of another sheet the two alone are weighed: a third is weighed over its own places
        tried_over(sheets.shapes[other], context, [&](const gp_Pnt& place) {
            const gp_Lin line = line_at(place);
            IntCurvesFace_ShapeIntersector& own = *sheets.crossed[index];
            own.Perform(line, -look.reach, look.reach);
            for (int k = 1; own.IsDone() && k <= own.NbPnt(); ++k) try_at(other, line, own.WParameter(k));
        });
    }
    QymShapeList solids;
    for (size_t other = 0; other < ways.size(); ++other)
        for (const ShadeWay way : ways[other]) add_shade(solids, sheets.shapes[other], look, way);
    return solids;
}

/// Whether a face is wide enough to be raised ([`SLIVER_WIDTH`]).
static bool wide_enough(const TopoDS_Shape& face) {
    GProp_GProps area;
    GProp_GProps round;
    BRepGProp::SurfaceProperties(face, area);
    BRepGProp::LinearProperties(face, round);
    return 2.0 * std::abs(area.Mass()) > SLIVER_WIDTH * round.Mass();
}

/// What `algo` left of `sheet`, as connected sheets added to `left`, the edges and the faces of it keeping in `laid`
/// their labels.
template <class Algo>
static void add_left(QymShape& laid, const TopoDS_Shape& sheet, Algo& algo, std::vector<TopoDS_Shape>& left) {
    edges_kept(laid, laid, sheet, algo);
    for (TopExp_Explorer ex(sheet, TopAbs_FACE); ex.More(); ex.Next()) {
        const QymLabel own = qym_label_of(laid.faces, ex.Current());
        for (QymShapeList::Iterator it(algo.Modified(ex.Current())); it.More(); it.Next())
            if (!laid.faces.IsBound(it.Value())) laid.faces.Bind(it.Value(), own);
    }
    BRep_Builder builder;
    TopoDS_Compound wide;
    builder.MakeCompound(wide);
    for (TopExp_Explorer ex(algo.Shape(), TopAbs_FACE); ex.More(); ex.Next())
        if (wide_enough(ex.Current())) builder.Add(wide, ex.Current());
    add_connected(wide, left);
}

/// WHAT OF THE SHEET `index` IS SEEN from the plane, as connected sheets added to `seen`: the whole of it, nothing, or
/// what the solids behind the nearer sheets leave. False where the cut by them fails.
static bool add_seen(const QymContext& cx, QymShape& laid, const Sheets& sheets, size_t index, const LookedFrom& look,
                     std::vector<TopoDS_Shape>& seen) {
    const TopoDS_Shape& sheet = sheets.shapes[index];
    const QymShapeList shade = shade_of(sheets, index, look, new IntTools_Context());
    if (shade.IsEmpty()) {
        seen.push_back(sheet);
        return true;
    }
    BRepAlgoAPI_Cut cut;
    QymShapeList whole;
    whole.Append(sheet);
    if (!qym_boolean_many(cut, cx, whole, shade, QymGaps::Kept)) return false;
    add_left(laid, sheet, cut, seen);
    return true;
}

/// The columns a face is kept within, and which of them met it once every sheet of it was tried.
struct Columns {
    std::vector<const QymShape*> solids;
    std::vector<bool> met;
    bool tried = false;

    /// Whether one of them met no sheet; never while a sheet is untried.
    bool missed() const { return tried && std::find(met.begin(), met.end(), false) != met.end(); }
};

/// WHAT OF `sheet` STANDS WITHIN THE COLUMNS, as connected sheets added to `kept`: the columns meet it all at once, so
/// two side by side leave one sheet. An edge a side of a column cut goes to `walls` with the label of that side. False
/// where the boolean fails.
static bool add_within(const QymContext& cx, QymShape& laid, const TopoDS_Shape& sheet, Columns& columns,
                       OutlineWalls& walls, std::vector<TopoDS_Shape>& kept) {
    BRepAlgoAPI_Common common;
    QymShapeList whole;
    QymShapeList solids;
    whole.Append(sheet);
    for (const QymShape* column : columns.solids) solids.Append(column->shape);
    if (!qym_boolean_many(common, cx, whole, solids, QymGaps::Kept)) return false;
    const size_t first = kept.size();
    add_left(laid, sheet, common, kept);
    for (const QymShape* column : columns.solids)
        for (TopExp_Explorer ex(column->shape, TopAbs_FACE); ex.More(); ex.Next()) {
            const QymLabel side = qym_label_of(column->faces, ex.Current());
            for (QymShapeList::Iterator it(common.Generated(ex.Current())); it.More(); it.Next())
                if (it.Value().ShapeType() == TopAbs_EDGE && !laid.edges.IsBound(it.Value()) &&
                    !walls.cut.IsBound(it.Value()))
                    walls.cut.Bind(it.Value(), side);
        }
    const occ::handle<IntTools_Context> context = new IntTools_Context();
    for (size_t index = 0; index < columns.solids.size(); ++index) {
        BRepClass3d_SolidClassifier inside(columns.solids[index]->shape);
        for (size_t at = first; at < kept.size() && !columns.met[index]; ++at)
            for (TopExp_Explorer ex(kept[at], TopAbs_FACE); ex.More(); ex.Next()) {
                gp_Pnt place;
                gp_Pnt2d uv;
                if (BOPTools_AlgoTools3D::PointInFace(TopoDS::Face(ex.Current()), place, uv, context) != 0) continue;
                inside.Perform(place, Precision::Confusion());
                if (inside.State() != TopAbs_OUT) columns.met[index] = true;
            }
    }
    return true;
}

/// THE SHEETS OF A FACE SEEN FROM A PLANE, added to `seen`: the face divided along its outline seen along the look,
/// each connected sheet that looks one way, less what of it another hides; `laid` holds their labels. False where the
/// face is not divided, or a hidden part is not cut away.
static bool add_parted(const QymContext& cx, const QymShape& source, const TopoDS_Face& face, LookedFrom look,
                       const TopoDS_Compound& outline, QymShape& laid, std::vector<TopoDS_Shape>& seen) {
    BRepAlgoAPI_Splitter split;
    if (!qym_split_by(split, cx, face, outline, QymCutterAs::Whole)) return false;
    laid.shape = split.Shape();
    edges_kept(laid, source, face, split);
    const QymLabel own = qym_label_of(source.faces, face);
    BRep_Builder builder;
    TopoDS_Compound front;
    TopoDS_Compound back;
    builder.MakeCompound(front);
    builder.MakeCompound(back);
    const occ::handle<IntTools_Context> context = new IntTools_Context();
    for (TopExp_Explorer ex(laid.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        // a piece with no place inside it is a sliver between two lines of the outline: it holds no layer
        const TopoDS_Face piece = TopoDS::Face(ex.Current());
        const std::optional<bool> ahead = looks_along(piece, look.along, context);
        if (!ahead) continue;
        if (!laid.faces.IsBound(piece)) laid.faces.Bind(piece, own);
        builder.Add(*ahead ? front : back, piece);
    }
    std::vector<TopoDS_Shape> connected;
    add_connected(front, connected);
    add_connected(back, connected);
    Sheets sheets;
    for (const TopoDS_Shape& sheet : connected) sheets.add(sheet);
    Bnd_Box box;
    BRepBndLib::Add(face, box);
    box.Add(look.at);
    look.reach = 2.0 * std::sqrt(box.SquareExtent());
    for (size_t index = 0; index < sheets.shapes.size(); ++index)
        if (!add_seen(cx, laid, sheets, index, look, seen)) return false;
    return true;
}

/// THE PLATES OF A FACE SEEN FROM A PLANE: each sheet of it ([`add_parted`]) thickened alone, side by side in one
/// shape. The plate of a whole round is one ring, and a column wider than the hole of the ring meets its front and its
/// back as one piece. With `columns` each sheet is first kept within them, so its walls stand along the normal of the
/// face. Null where a sheet does not take its thickness, or its hidden part is not cut away, or a column met nothing.
static std::unique_ptr<QymShape> parted_plate(const QymContext& cx, const QymShape& source, const TopoDS_Face& face,
                                              double thickness, const LookedFrom& look, Columns* columns) {
    const TopoDS_Compound outline = outline_of(face, look.along);
    // a face that looks one way all over is one sheet, and hides nothing of itself
    const bool one_way = !TopExp_Explorer(outline, TopAbs_EDGE).More();
    if (one_way && columns == nullptr) return sheet_plate(source, face, thickness, nullptr);
    const QymLabel own = qym_label_of(source.faces, face);
    OutlineWalls walls{own, 0, {}};
    QymShape laid;
    std::vector<TopoDS_Shape> seen;
    if (one_way) {
        laid.shape = face;
        laid.faces.Bind(face, own);
        for (TopExp_Explorer ex(face, TopAbs_EDGE); ex.More(); ex.Next())
            if (!laid.edges.IsBound(ex.Current()))
                laid.edges.Bind(ex.Current(), qym_label_of(source.edges, ex.Current()));
        seen.push_back(face);
    } else if (!add_parted(cx, source, face, look, outline, laid, seen)) {
        return nullptr;
    }
    if (columns != nullptr) {
        std::vector<TopoDS_Shape> kept;
        for (const TopoDS_Shape& sheet : seen)
            if (!add_within(cx, laid, sheet, *columns, walls, kept)) return nullptr;
        columns->tried = true;
        if (columns->missed()) return nullptr;
        seen.swap(kept);
    }
    std::vector<std::unique_ptr<QymShape>> plates;
    for (const TopoDS_Shape& sheet : seen) {
        plates.push_back(sheet_plate(laid, sheet, thickness, &walls));
        if (!plates.back()) return nullptr;
    }
    if (plates.empty()) return nullptr;
    return qym_side_by_side(plates, QymLabelsKept::Every);
}

/// The plates of `face` as `of` parts it, into `plate`; null in it where they are not built.
static QymStatus parted_as_asked(const QymContext& cx, const QymShape& source, const TopoDS_Face& face,
                                 double thickness, const QymPlateOf& of, std::unique_ptr<QymShape>& plate) {
    const bool within = of.tag == QymPlateOfTag::Within;
    const QymPlateParted& parted = within ? of.within.parted : of.parted;
    gp_Dir along;
    if (!qym_dir(parted.along, along)) return qym_fault("thicken/parted", "the direction has no length");
    const LookedFrom look{qym_pnt(parted.from), along, 0.0};
    if (!within) {
        plate = parted_plate(cx, source, face, thickness, look, nullptr);
        return qym_ok();
    }
    Columns columns;
    for (const QymShape* column : qym_items(of.within.columns)) {
        if (!qym_alive(column)) return qym_not_held(QymInput::Tool, "thicken/columns");
        columns.solids.push_back(column);
    }
    if (columns.solids.empty()) return qym_fault("thicken/columns", "no column to keep the face within");
    columns.met.assign(columns.solids.size(), false);
    plate = parted_plate(cx, source, face, thickness, look, &columns);
    if (columns.missed())
        return qym_refuse(QymReason::NothingInCommon, "thicken/columns", "a contour does not meet the face");
    return qym_ok();
}

extern "C" QymStatus qym_build_thicken(const QymContext* cx, const QymThickenAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("thicken", [&]() -> QymStatus {
        const QymStatus need = qym_need("thicken", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "thicken");
        if (ask->join.tag == QymPlateJoinTag::Into && !qym_alive(ask->join.into.body))
            return qym_not_held(QymInput::Join, "thicken");
        // the sign sets the side the plate grows to; a plate of no thickness is no solid
        if (!(std::abs(ask->thickness) > 0.0)) return qym_not_above_zero(QymSizeName::Thickness, "thicken");
        const QymShape source = qym_own_copy(*cx, *ask->source);
        std::unique_ptr<QymShape> plate;
        const bool parted = ask->of.tag != QymPlateOfTag::Whole;
        if (qym_kind_of(source.shape) == QymBodyKind::Sheet && !parted) {
            // A SHEET IS THICKENED WHOLE: on a surface sewn out of pieces, thickening face by face gives a stack of
            // plates instead of a cover
            plate = offset_plate(source, source.shape, ask->thickness, nullptr);
        } else {
            const QymByName by = qym_find_by_name(source, TopAbs_FACE, ask->face);
            const QymLostFacts lost = by.lost;
            const std::vector<TopoDS_Shape> found = qym_elements_of(by);
            if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "thicken/face");
            const TopoDS_Face face = TopoDS::Face(found.front());
            if (parted) {
                const QymStatus made = parted_as_asked(*cx, source, face, ask->thickness, ask->of, plate);
                if (!qym_is_ok(made)) return made;
            } else {
                plate = sheet_plate(source, face, ask->thickness, nullptr);
            }
        }
        if (!plate) return qym_refuse(QymReason::ThickenNotBuilt, "thicken/offset", "the face could not be thickened");
        if (ask->join.tag != QymPlateJoinTag::Into) return qym_hand_out(std::move(plate), out, "thicken/result");
        // THE PLATE RETURNS INTO THE PART IT JOINS: as a second body it was painted another colour, a second part on
        // screen where there should be one. It enters the union already labelled.
        // the plate joined to the body it was raised from stands on that very body's face: the shared face is what the
        // union glues along, so a body joined to itself is not copied a second time
        const bool itself = ask->join.into.body == ask->source;
        const QymShape other = itself ? QymShape() : qym_own_copy(*cx, *ask->join.into.body);
        const QymShape& into = itself ? source : other;
        BRepAlgoAPI_Fuse join;
        if (!qym_boolean(join, *cx, into.shape, plate->shape, QymGaps::Kept))
            return qym_refuse(QymReason::PlateNotJoined, "thicken/join", "the plate did not join the part");
        QymBuilderHistory history(join);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&into, QymCarry::Everything, "thicken"});
        spec.operands.push_back(QymOperand{plate.get(), QymCarry::RecipeOnly, "thicken/plate"});
        spec.unify = QymUnify::Merge;
        return qym_hand_out(qym_result(history, join.Shape(), spec), out, "thicken/result");
    });
}
