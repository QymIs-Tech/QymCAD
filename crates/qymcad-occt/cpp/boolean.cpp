// WHOLE SHAPES: the boolean of two bodies, the copies of a pattern united in one operation, the mirror, the move and
// the scale of a body, the split of a body by a plane into the pieces of one part, and one solid taken out of several.
// Every boolean is an object built through `qym_boolean`/`qym_boolean_many`, so it takes the session's parallel switch;
// the bodies handed are worked on as copies of their own, since a boolean may raise the tolerances of what it is given.
// The boolean of two bodies and the union of many are tried again with the gaps of the weld closed where the exact one
// did not come clean (`taken`).

#include <BOPAlgo_Tools.hxx>
#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepAlgoAPI_Section.hxx>
#include <BRepAlgoAPI_Splitter.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_Copy.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepGProp.hxx>
#include <BRep_Builder.hxx>
#include <GProp_GProps.hxx>
#include <ShapeAnalysis_FreeBounds.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_SequenceOfShape.hxx>
#include <NCollection_HSequence.hxx>
#include <TopoDS_Compound.hxx>
#include <TopExp_Explorer.hxx>
#include <algorithm>
#include <cstdio>
#include <functional>

#include "common.hpp"
#include <NCollection_IndexedMap.hxx>
#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include "collections.hpp"

namespace {

/// How far apart the ends of two edges of a section may stand and still be joined into one wire, mm.
constexpr double SECTION_JOIN = 1e-4;

QymStatus empty_result(const char* where, const char* what) { return qym_refuse(QymReason::EmptyResult, where, what); }

/// THE LABELS OF A COPY OF A BODY: a face the source names becomes the `Instance` `copy` after that name, any other
/// face label is let go, and the edges are left to the walk. An instance is not the same face but the image of a face
/// under a placement: carrying the source's names, every copy wore the names of the original (measured: 18 faces under
/// 6 names), and a reference to a face of the second copy silently found the first. The edges of a copy are named
/// after the pairs of its faces, which are new.
void as_instance(QymShape& made, uint32_t copy) {
    std::vector<TopoDS_Shape> let_go;
    for (QymLabels::Iterator it(made.faces); it.More(); it.Next()) {
        if (it.Value().kind == QymLabelKind::Named)
            made.faces.ChangeFind(it.Key()) = qym_role_after(QymFaceRole::Instance, copy, 0, it.Value().name);
        else
            let_go.push_back(it.Key());
    }
    for (const TopoDS_Shape& f : let_go) made.faces.UnBind(f);
    made.edges.Clear();
    made.split_of.Clear();
    made.split_index.Clear();
}

/// A body placed by `t`, its labels carried through the placing; as `Copy::Instance`, labelled as instance `copy`.
enum class Copy { AsIs, Instance };
/// A body transformed as a whole (a placement, a scale): its labels carried as they are, or turned into those of copy
/// `copy` of a pattern. The body is only read: the transform copies its geometry (`copy` on), so the body handed stays
/// as it was. THE door of every transformed body - a copy of a pattern, a move, a scale.
std::unique_ptr<QymShape> placed(const QymShape& own, const gp_Trsf& t, Copy kind, uint32_t copy) {
    BRepBuilderAPI_Transform tr(own.shape, t, true);
    if (!tr.IsDone()) return nullptr;
    QymBuilderHistory history(tr);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&own, QymCarry::Everything, "copy"});
    if (kind == Copy::Instance) spec.recipe = [copy](QymShape& made, QymCounters&) { as_instance(made, copy); };
    return qym_result(history, tr.Shape(), spec);
}

/// WHETHER A BOOLEAN CAME CLEAN: a body, with no face a crack narrower than the weld and no tolerance past the ceiling
/// of a result. Faces meeting within a hair of one another leave what this refuses: a wall of a block standing 2e-5
/// off a face of the tool cut 8 faces and 500.0010 mm^3 where 6 and 500.0000 are drawn, the crack 2e-5 wide; the
/// right results of 256 cases measured were none narrower than 1.6e-3.
bool came_clean(const QymContext& cx, const TopoDS_Shape& s) {
    if (qym_kind_of(s) == QymBodyKind::Empty) return false;
    if (qym_largest_tolerance(s) > cx.tolerances.held) return false;
    for (TopExp_Explorer f(s, TopAbs_FACE); f.More(); f.Next())
        if (qym_crack_face(f.Current(), cx.tolerances.weld)) return false;
    return true;
}

/// THE BOOLEAN `run` MAKES ON `exact`, AND ON `welded` WITH THE GAPS OF THE WELD CLOSED where the exact one did not
/// come clean (`came_clean`); the welded one is taken only where it comes clean itself, else the exact one stands. The
/// result to take, null where the exact one made none. Gaps closed always would have spoiled what the exact boolean
/// gets right: a ball sunk 2e-5 into a block came out two bodies, tolerances up to 2.3e-2; tried only after the exact
/// one, 233 of 256 cases measured came right against 184 exact alone, and none the exact one got right was lost. A
/// cylinder crossing its twin tilted 1e-7 rad had nothing in common exact, 392.69908 mm^3 welded (pi 25 5).
BRepAlgoAPI_BooleanOperation* taken(const QymContext& cx, BRepAlgoAPI_BooleanOperation& exact,
                                    BRepAlgoAPI_BooleanOperation& welded,
                                    const std::function<bool(BRepAlgoAPI_BooleanOperation&)>& run) {
    const bool made = run(exact);
    if (made && came_clean(cx, exact.Shape())) return &exact;
    welded.SetFuzzyValue(cx.tolerances.weld);
    if (run(welded) && came_clean(cx, welded.Shape())) return &welded;
    return made ? &exact : nullptr;
}

/// ONE UNION OF MANY BODIES: every argument intersected once rather than a chain of pairwise unions. The chain
/// accumulated error: on a hollow part with a conical wall the third union came out empty, and on neighbouring
/// combinations the same union gave different volumes by the order of its operands (3954.2 against 4008.1). The first
/// body gives every label, the others the labels their recipes made, and faces left split along a seam are merged.
QymStatus united(const QymContext& cx, const std::vector<const QymShape*>& parts, std::unique_ptr<QymShape>& out) {
    QymShapeList args;
    QymShapeList tools;
    for (const QymShape* p : parts) (args.IsEmpty() ? args : tools).Append(p->shape);
    BRepAlgoAPI_Fuse exact;
    BRepAlgoAPI_Fuse welded;
    BRepAlgoAPI_BooleanOperation* fuse = taken(cx, exact, welded, [&](BRepAlgoAPI_BooleanOperation& algo) {
        return qym_boolean_many(algo, cx, args, tools);
    });
    // An empty union is not a result but lost copies: four copies over 360 deg once gave a body of 2078 instead of
    // about 8000, three copies of four gone without a word.
    if (fuse == nullptr || qym_kind_of(fuse->Shape()) == QymBodyKind::Empty)
        return empty_result("union", "the union of the bodies came out empty");
    QymBuilderHistory history(*fuse);
    QymResultSpec spec;
    for (const QymShape* p : parts)
        spec.operands.push_back(
            QymOperand{p, spec.operands.empty() ? QymCarry::Everything : QymCarry::RecipeOnly, "union"});
    spec.unify = QymUnify::Merge;
    out = qym_result(history, fuse->Shape(), spec);
    return qym_ok();
}

}  // namespace

// --- the boolean of two bodies ---------------------------------------------------------------------------------------

extern "C" QymStatus qym_build_boolean(const QymContext* cx, const QymBooleanAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("boolean", [&]() -> QymStatus {
        const QymStatus need = qym_need("boolean", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->base)) return qym_not_held(QymInput::Source, "boolean");
        if (!qym_alive(ask->tool)) return qym_not_held(QymInput::Tool, "boolean");
        const QymShape base = qym_own_copy(*ask->base);
        const QymShape tool = qym_own_copy(*ask->tool);
        // TWO LABEL SPACES MERGE rather than one being renumbered: the base gives every label, the tool the labels its
        // recipe made, so the wall of a pocket keeps the label of the tool's wall instead of a number of the walk that
        // drifted with any edit of the tool. The kind of operation travels into the refusal: "the cut came out empty"
        // and "the union came out empty" send whoever mends it to different places, and an empty common part is two
        // bodies with nothing in common, the reason the intent of an intersection gives.
        const auto finish = [&](BRepAlgoAPI_BooleanOperation& exact, BRepAlgoAPI_BooleanOperation& welded,
                                QymReason empty, const char* what) -> QymStatus {
            BRepAlgoAPI_BooleanOperation* algo = taken(*cx, exact, welded, [&](BRepAlgoAPI_BooleanOperation& one) {
                return qym_boolean(one, *cx, base.shape, tool.shape);
            });
            if (algo == nullptr || qym_kind_of(algo->Shape()) == QymBodyKind::Empty)
                return qym_refuse(empty, "boolean/result", what);
            QymBuilderHistory history(*algo);
            QymResultSpec spec;
            spec.operands.push_back(QymOperand{&base, QymCarry::Everything, "boolean/base"});
            spec.operands.push_back(QymOperand{&tool, QymCarry::RecipeOnly, "boolean/tool"});
            spec.unify = QymUnify::Merge;
            return qym_hand_out(qym_result(history, algo->Shape(), spec), out, "boolean/result");
        };
        switch (ask->joining) {
            case QymJoining::Add: {
                BRepAlgoAPI_Fuse exact;
                BRepAlgoAPI_Fuse welded;
                return finish(exact, welded, QymReason::EmptyResult, "the union of the two bodies came out empty");
            }
            case QymJoining::Cut: {
                BRepAlgoAPI_Cut exact;
                BRepAlgoAPI_Cut welded;
                return finish(exact, welded, QymReason::EmptyResult, "the cut left nothing of the base body");
            }
            case QymJoining::Intersect: {
                BRepAlgoAPI_Common exact;
                BRepAlgoAPI_Common welded;
                return finish(exact, welded, QymReason::NothingInCommon, "the two bodies have nothing in common");
            }
        }
        return qym_fault("boolean", "unknown joining");
    });
}

// --- the pattern -----------------------------------------------------------------------------------------------------

extern "C" QymStatus qym_build_pattern(const QymContext* cx, const QymPatternAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("pattern", [&]() -> QymStatus {
        const QymStatus need = qym_need("pattern", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "pattern");
        if (!qym_slice_ok(ask->copies)) return qym_fault("pattern", "null placement list");
        if (ask->copies.len < 2) return qym_nothing_named(QymNamed::Copies, "pattern");
        const QymShape own = qym_own_copy(*ask->source);
        // Copy zero is the source in its own place and keeps its labels: references made before the pattern existed
        // keep working. Every other copy is labelled before the union: after it every copy would carry the labels of
        // the original, and nothing would be left to tell them apart.
        std::vector<std::unique_ptr<QymShape>> copies;
        uint32_t k = 0;
        for (const QymPlacement& p : qym_items(ask->copies)) {
            if (k++ == 0) continue;
            gp_Trsf t;
            if (!qym_trsf(p, t)) return qym_fault("pattern/copy", "a placement spans no volume");
            copies.push_back(placed(own, t, Copy::Instance, k - 1));
            if (!copies.back()) return qym_fault("pattern/copy", "a copy could not be placed");
        }
        std::vector<const QymShape*> parts{&own};
        for (const auto& c : copies) parts.push_back(c.get());
        std::unique_ptr<QymShape> made;
        const QymStatus joined = united(*cx, parts, made);
        if (!qym_is_ok(joined)) return joined;
        return qym_hand_out(std::move(made), out, "pattern/result");
    });
}

// --- the mirror ------------------------------------------------------------------------------------------------------

extern "C" QymStatus qym_build_mirror(const QymContext* cx, const QymMirrorAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("mirror", [&]() -> QymStatus {
        const QymStatus need = qym_need("mirror", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "mirror");
        if (ask->keeps != QymMirrorKeeps::Image && ask->keeps != QymMirrorKeeps::Both)
            return qym_fault("mirror", "unknown keeps");
        if (ask->image != QymImageNames::Source && ask->image != QymImageNames::Instance)
            return qym_fault("mirror", "unknown image names");
        gp_Pln plane;
        if (!qym_pln(ask->plane, plane)) return qym_fault("mirror", "the plane has no normal");
        gp_Trsf t;
        t.SetMirror(plane.Position().Ax2());
        const QymShape own = qym_own_copy(*ask->source);
        // the image labelled as the second instance of the operation, or left with the labels it reflects: kept beside
        // the original without labels of its own, the two halves could not be told apart
        std::unique_ptr<QymShape> image =
            placed(own, t, ask->image == QymImageNames::Instance ? Copy::Instance : Copy::AsIs, 1);
        if (!image) return qym_fault("mirror", "the image could not be made");
        if (ask->keeps == QymMirrorKeeps::Image) return qym_hand_out(std::move(image), out, "mirror/result");
        std::unique_ptr<QymShape> made;
        const QymStatus joined = united(*cx, {&own, image.get()}, made);
        if (!qym_is_ok(joined)) return joined;
        // Mirroring a hollow part about one of its own faces is beyond the kernel: the union of the halves leaves extra
        // shells and no repair resolves them (tried five ways). The cause is said instead of a broken body.
        if (qym_validity(*made, cx->parallel) == QymValidity::Broken)
            return qym_refuse(QymReason::MirrorOfHollowBody, "mirror/union",
                              "the union of the halves is not a sound solid");
        return qym_hand_out(std::move(made), out, "mirror/result");
    });
}

// --- move and scale --------------------------------------------------------------------------------------------------

extern "C" QymStatus qym_build_move(const QymContext* cx, const QymMoveAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("move", [&]() -> QymStatus {
        const QymStatus need = qym_need("move", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "move");
        gp_Trsf t;
        if (!qym_trsf(ask->by, t)) return qym_fault("move", "the placement spans no volume");
        if (ask->image != QymImageNames::Source && ask->image != QymImageNames::Instance)
            return qym_fault("move", "unknown image names");
        if (ask->image == QymImageNames::Instance && ask->instance == 0)
            return qym_fault("move", "copy 0 of a pattern is the source: its labels are kept");
        const Copy kind = ask->image == QymImageNames::Instance ? Copy::Instance : Copy::AsIs;
        auto made = placed(*ask->source, t, kind, ask->instance);
        if (!made) return qym_fault("move", "the body could not be transformed");
        return qym_hand_out(std::move(made), out, "move");
    });
}

extern "C" QymStatus qym_build_scale(const QymContext* cx, const QymScaleAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("scale", [&]() -> QymStatus {
        const QymStatus need = qym_need("scale", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "scale");
        if (!(ask->factor > 0.0)) return qym_fault("scale", "a scale factor of zero or below");
        gp_Trsf t;
        t.SetScale(gp::Origin(), ask->factor);
        auto made = placed(*ask->source, t, Copy::AsIs, 0);
        if (!made) return qym_fault("scale", "the body could not be scaled");
        return qym_hand_out(std::move(made), out, "scale");
    });
}

// --- the split of a body ---------------------------------------------------------------------------------------------

namespace {

/// A piece of a split and where it stands along the normal of the plane.
struct Piece {
    TopoDS_Shape solid;
    double along;
};

/// `body` split by the faces of `cutter`; whether the splitter gave a result with no error.
bool split_by(BRepAlgoAPI_Splitter& algo, const QymContext& cx, const TopoDS_Shape& body, const TopoDS_Shape& cutter) {
    QymShapeList args;
    QymShapeList tools;
    args.Append(body);
    for (TopExp_Explorer ex(cutter, TopAbs_FACE); ex.More(); ex.Next()) tools.Append(ex.Current());
    return qym_boolean_many(algo, cx, args, tools) && !algo.HasErrors();
}

/// THE FACES OF `plane` BOUNDED BY THE OUTLINES the plane cuts through `body`, every wire of the section closed: the
/// faces as OCCT lays wires on a plane (`BOPAlgo_Tools::WiresToFaces`), the outer outlines and their holes told apart
/// and turned, one face to each outer outline; a void compound where the section has no wire or one left open.
TopoDS_Shape section_faces(const QymContext& cx, const TopoDS_Shape& body, const gp_Pln& plane) {
    BRepAlgoAPI_Section section(body, plane, false);
    qym_configure(section, cx);
    section.Approximation(true);
    section.Build();
    TopoDS_Compound none;
    BRep_Builder bb;
    bb.MakeCompound(none);
    if (!section.IsDone()) return none;
    occ::handle<NCollection_HSequence<TopoDS_Shape>> edges = new NCollection_HSequence<TopoDS_Shape>;
    for (TopExp_Explorer ex(section.Shape(), TopAbs_EDGE); ex.More(); ex.Next()) edges->Append(ex.Current());
    if (edges->IsEmpty()) return none;
    const occ::handle<NCollection_HSequence<TopoDS_Shape>> wires =
        ShapeAnalysis_FreeBounds::ConnectEdgesToWires(edges, SECTION_JOIN, false);
    if (wires.IsNull() || wires->IsEmpty()) return none;
    TopoDS_Compound all;
    bb.MakeCompound(all);
    for (int i = 1; i <= wires->Length(); ++i) {
        if (!BRep_Tool::IsClosed(wires->Value(i))) return none;
        bb.Add(all, wires->Value(i));
    }
    TopoDS_Shape faces;
    if (!BOPAlgo_Tools::WiresToFaces(all, faces)) return none;
    return faces;
}

/// Whether every solid of `pieces` lies on one side of `plane`, within the tolerance of its vertices: a split only
/// partly done leaves a solid across the plane.
bool each_on_one_side(const TopoDS_Shape& pieces, const gp_Pln& plane) {
    for (TopExp_Explorer sx(pieces, TopAbs_SOLID); sx.More(); sx.Next()) {
        bool above = false;
        bool below = false;
        for (TopExp_Explorer vx(sx.Current(), TopAbs_VERTEX); vx.More(); vx.Next()) {
            const TopoDS_Vertex v = TopoDS::Vertex(vx.Current());
            const gp_Vec to(plane.Location(), BRep_Tool::Pnt(v));
            const double along = to.Dot(gp_Vec(plane.Axis().Direction()));
            if (along > BRep_Tool::Tolerance(v)) above = true;
            if (along < -BRep_Tool::Tolerance(v)) below = true;
        }
        if (above && below) return false;
    }
    return true;
}

/// THE PIECES OF A SPLIT SET APART, each owning its section: the splitter leaves the section face, its edges and its
/// vertices shared by the pieces either side, and pieces sharing a face are no closed solids. Measured on a block of
/// 30 x 20 x 10 split at mid height: 11 faces where two closed pieces have 12, and the mesh of the result held 6650
/// mm^3 for 6000 - the shared section drawn once, facing one piece - so a piece moved or written alone took the section
/// away from the other. The first piece is kept as the splitter made it; every other piece is copied whole
/// (`BRepBuilderAPI_Copy`, the surfaces shared, so the faces of one surface are still told as one). An element the copy
/// shares with the first piece has two images, itself and its copy: the first keeps the label, the copy is named a
/// piece of it - the section face of the second piece a piece of the section. The solids of the result in the order of
/// the pieces, what became of each element written into `apart`; an empty list when a copy failed.
std::vector<TopoDS_Shape> set_apart(const std::vector<Piece>& pieces, QymImagesHistory& apart) {
    std::vector<TopoDS_Shape> solids;
    QymShapeSet first;
    for (const TopAbs_ShapeEnum type : {TopAbs_FACE, TopAbs_EDGE})
        for (TopExp_Explorer ex(pieces.front().solid, type); ex.More(); ex.Next()) first.Add(ex.Current());
    solids.push_back(pieces.front().solid);
    for (size_t k = 1; k < pieces.size(); ++k) {
        BRepBuilderAPI_Copy copy(pieces[k].solid, false);
        if (!copy.IsDone() || copy.Shape().IsNull()) return {};
        for (const TopAbs_ShapeEnum type : {TopAbs_FACE, TopAbs_EDGE}) {
            QymShapeIndex elements;
            TopExp::MapShapes(pieces[k].solid, type, elements);
            for (int i = 1; i <= elements.Extent(); ++i) {
                const QymShapeList& made = copy.Modified(elements(i));
                if (made.IsEmpty()) continue;
                if (!apart.images.IsBound(elements(i)) && first.Contains(elements(i)))
                    apart.Add(elements(i), elements(i));
                apart.Add(elements(i), made.First());
            }
        }
        solids.push_back(copy.Shape());
    }
    return solids;
}

}  // namespace

extern "C" QymStatus qym_build_split_body(const QymContext* cx, const QymPlaneAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("split", [&]() -> QymStatus {
        const QymStatus need = qym_need("split", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Source, "split");
        if (qym_kind_of(ask->shape->shape) != QymBodyKind::Solid)
            return qym_refuse(QymReason::NeedsSolid, "split", "only a solid is split into pieces");
        gp_Pln plane;
        if (!qym_pln(ask->plane, plane)) return qym_fault("split", "the plane has no normal");
        const QymShape own = qym_own_copy(*ask->shape);
        Bnd_Box box;
        BRepBndLib::Add(own.shape, box);
        if (box.IsVoid()) return empty_result("split", "the body holds nothing");
        const double diag = std::sqrt(box.SquareExtent());
        // a face of the plane wider than the body cuts it whole; an unbounded plane is a worse argument of a splitter
        TopoDS_Shape cutter = qym_plane_face(plane, gp_Pnt((box.CornerMin().XYZ() + box.CornerMax().XYZ()) * 0.5), diag);
        BRepAlgoAPI_Splitter wide;
        if (!split_by(wide, *cx, own.shape, cutter))
            return empty_result("split/build", "the body could not be split by the plane");
        BRepAlgoAPI_Splitter bounded;
        BRepAlgoAPI_Splitter* algo = &wide;
        // A FACE BOUNDED BY THE SECTION where the wide face cuts the faces of the body and leaves it one solid: measured
        // on a shaft of R8 x 40 with a thread over 24, split at 12, the wide face cut 24 faces into 28 and gave one
        // solid, with no word of a fault; the face of the plane bounded by the closed outline the plane cuts through the
        // body gives the two pieces.
        if (qym_count(wide.Shape(), TopAbs_SOLID) < 2) {
            const TopoDS_Shape section = section_faces(*cx, own.shape, plane);
            if (TopExp_Explorer(section, TopAbs_FACE).More() && split_by(bounded, *cx, own.shape, section) &&
                qym_count(bounded.Shape(), TopAbs_SOLID) >= 2 && each_on_one_side(bounded.Shape(), plane)) {
                cutter = section;
                algo = &bounded;
            }
        }
        // THE SECTION FACE COMES FROM THE CUTTING PLANE: the tool is a real face and the history reports what it
        // became, so the section of every piece is labelled from it. Without a label it was a number of the walk in
        // every piece, and everything built at the place of the cut stands on it.
        const std::unique_ptr<QymShape> knife = qym_born(cutter, [&](QymShape& q, QymCounters&) {
            for (TopExp_Explorer ex(cutter, TopAbs_FACE); ex.More(); ex.Next())
                q.faces.Bind(ex.Current(), qym_role(QymFaceRole::CutSection, 0, 0));
        });
        if (!knife) return qym_fault("split", "the cutting face was not made");
        // the pieces in order along the normal of the plane, so the place of a piece does not follow the walk
        std::vector<Piece> pieces;
        for (TopExp_Explorer ex(algo->Shape(), TopAbs_SOLID); ex.More(); ex.Next()) {
            GProp_GProps props;
            BRepGProp::VolumeProperties(ex.Current(), props);
            pieces.push_back(Piece{
                ex.Current(), gp_Vec(plane.Location(), props.CentreOfMass()).Dot(gp_Vec(plane.Axis().Direction()))});
        }
        // NO CUT HAPPENED: a single piece means the plane missed the solid; without the check the operation would
        // succeed and change nothing
        if (pieces.size() < 2)
            return qym_refuse(QymReason::PlaneCrossesNoFace, "split", "the plane does not cut the body");
        std::stable_sort(pieces.begin(), pieces.end(),
                         [](const Piece& a, const Piece& b) { return a.along < b.along; });
        QymImagesHistory apart;
        const std::vector<TopoDS_Shape> solids = set_apart(pieces, apart);
        if (solids.empty()) return qym_fault("split/apart", "a piece could not be set apart from the others");
        BRep_Builder bb;
        TopoDS_Compound all;
        bb.MakeCompound(all);
        for (const TopoDS_Shape& solid : solids) bb.Add(all, solid);
        QymBuilderHistory split(*algo);
        QymChainHistory history(split, apart);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&own, QymCarry::Everything, "split/body"});
        spec.operands.push_back(QymOperand{knife.get(), QymCarry::RecipeOnly, "split/plane"});
        // the faces a piece holds of one round face are merged: the splitter cuts a round face at its seam too, and a
        // piece taken as a body kept a bore in two faces side by side on one cylinder (a ring turned about Y split at
        // z 0.4, its seam at z 0: u 6.149..6.283 and 0..3.275). The pieces share no edge, so no face of one joins a
        // face of another.
        spec.unify = QymUnify::Merge;
        return qym_hand_out(qym_result(history, all, spec), out, "split/result");
    });
}

// --- one solid of several --------------------------------------------------------------------------------------------

extern "C" QymStatus qym_build_take_solid(const QymContext* cx, const QymTakeSolidAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("take-solid", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("take-solid", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "take-solid");
        const QymShape& s = *ask->source;
        TopoDS_Shape taken;
        uint32_t solids = 0;
        for (TopExp_Explorer ex(s.shape, TopAbs_SOLID); ex.More(); ex.Next(), ++solids)
            if (solids == ask->solid) taken = ex.Current();
        if (taken.IsNull()) {
            QymReasonFacts facts = qym_facts();
            facts.solid_missing.solid = ask->solid;
            facts.solid_missing.solids = solids;
            return qym_refuse_with(QymReason::SolidMissing, facts, "take-solid", "the body has no solid at that place");
        }
        // THE SOLID IS THE BODY'S OWN, not rebuilt: every face and edge keeps its label, so a fillet on a piece that
        // became a body of its own still finds its edges. The body is only read.
        std::unique_ptr<QymShape> made = qym_born(taken, [&](QymShape& q, QymCounters&) {
            const auto keep = [&](TopAbs_ShapeEnum type, const QymLabels& from, QymLabels& into) {
                for (TopExp_Explorer ex(taken, type); ex.More(); ex.Next())
                    if (const QymLabel* label = from.Seek(ex.Current())) into.Bind(ex.Current(), *label);
            };
            keep(TopAbs_FACE, s.faces, q.faces);
            keep(TopAbs_EDGE, s.edges, q.edges);
            keep(TopAbs_FACE, s.split_of, q.split_of);
            keep(TopAbs_EDGE, s.beside, q.beside);
            for (TopExp_Explorer ex(taken, TopAbs_FACE); ex.More(); ex.Next())
                if (const uint32_t* at = s.split_index.Seek(ex.Current())) q.split_index.Bind(ex.Current(), *at);
        });
        return qym_hand_out(std::move(made), out, "take-solid/result");
    });
}
