// FACES TAKEN AWAY OR DIVIDED: faces removed and healed over, faces split along a plane without cutting the body, and
// a sheet trimmed by another shape. None copies the body it is handed: the removal's builders run non-destructively
// inside (a block of 20 bevelled 3, its bevel removed, byte for byte the same before and after), the split runs the
// non-destructive splitter, and the trim hands the shapes as held to the non-destructive boolean (`qym_boolean_many`).

#include <TopoDS_Solid.hxx>
#include <TopoDS_Compound.hxx>
#include <ElSLib.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBndLib.hxx>
#include <Bnd_Box.hxx>
#include <BRepAlgoAPI_Splitter.hxx>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRep_Builder.hxx>
#include <TopExp.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shell.hxx>

#include <map>

#include "common.hpp"
#include "taken_off.hpp"
#include <NCollection_List.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

static int count_faces(const TopoDS_Shape& s) {
    QymShapeIndex faces;
    TopExp::MapShapes(s, TopAbs_FACE, faces);
    return faces.Extent();
}

// --- faces removed ---------------------------------------------------------------------------------------------------

/// REMOVE FACES AND HEAL OVER THEM (defeaturing): the faces are taken away and their neighbours extended so the solid
/// stays closed - how a rounding, a chamfer or a boss is removed without taking the timeline apart. Where the
/// neighbours cannot be extended (the face carries the whole shape, the one side of a cylinder) the algorithm does not
/// converge, and that is refused rather than a broken solid handed on.
extern "C" QymStatus qym_build_remove_faces(const QymContext* cx, const QymFaceSetAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("remove faces", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("remove faces", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "remove faces");
        if (!qym_slice_ok(ask->faces)) return qym_fault("remove faces", "null list of faces");
        if (ask->faces.len == 0) return qym_nothing_named(QymNamed::Faces, "remove faces");
        // the defeaturing writes into no shape it is handed: no copy
        const QymShape& body = *ask->source;
        const QymByName by = qym_find_by_name(body, TopAbs_FACE, ask->faces);
        const QymLostFacts lost = by.lost;
        const std::vector<TopoDS_Shape> found = qym_elements_of(by);
        if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "remove faces/faces");
        QymShapeList faces;
        for (const TopoDS_Shape& f : found) faces.Append(f);
        // all at once, or group by group where all at once leaves a group (`qym_taken_off`)
        const QymTakenOff taken = qym_taken_off(*cx, body.shape, faces);
        if (taken.steps.empty())
            return qym_refuse(QymReason::RemoveFacesNotClosed, "remove faces/build",
                              "the body could not be closed after removing these faces");
        // THE ALGORITHM CAN SAY IT SUCCEEDED HAVING REMOVED NOTHING (the neighbours could not be extended, the corner
        // spheres of a rounding stayed), or some of them: a person presses Enter, a step appears and the part is the
        // same. The faces asked are looked for on what is left.
        bool none_off = true;
        for (QymShapeList::Iterator it(faces); it.More(); it.Next())
            none_off = none_off && !taken.images(it.Value()).IsEmpty();
        const QymShapeList left = taken.left_of(faces);
        if (none_off)
            return qym_refuse(QymReason::RemovedNoFace, "remove faces/result",
                              "the body came back with the faces asked still on it");
        if (!left.IsEmpty())
            return qym_refuse(QymReason::RemoveFacesNotClosed, "remove faces/build",
                              "the body could not be closed over some of these faces");
        QymTakenOffHistory history(taken);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "remove faces"});
        return qym_hand_out(qym_result(history, taken.shape, spec), out, "remove faces/result");
    });
}

// --- faces split by a plane ------------------------------------------------------------------------------------------

/// SPLIT FACES ALONG A PLANE, the body staying one: the shells of each solid split by a face of the plane bounded past
/// the body, non-destructively (`BRepAlgoAPI_Splitter`) - the feature splitter wrote into the body it was handed on its
/// first run - and each solid closed again of its shells split. The pieces of a split face are recorded as its pieces
/// by the naming door. A block of 20 bevelled 3 split at z = 10: 34 faces, 7804.6961 mm^3, the block as it was.
extern "C" QymStatus qym_build_split_faces(const QymContext* cx, const QymPlaneAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("split faces", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("split faces", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Source, "split faces");
        gp_Pln plane;
        if (!qym_pln(ask->plane, plane)) return qym_fault("split faces", "the plane has no normal");
        const QymShape& body = *ask->shape;
        // the face of the plane bounded past the box of the body, every corner of the box projected onto it
        Bnd_Box box;
        BRepBndLib::Add(body.shape, box);
        if (box.IsVoid()) return qym_fault("split faces", "the body has no box");
        double x0 = 0.0, y0 = 0.0, z0 = 0.0, x1 = 0.0, y1 = 0.0, z1 = 0.0;
        box.Get(x0, y0, z0, x1, y1, z1);
        double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
        bool first = true;
        for (const double x : {x0, x1})
            for (const double y : {y0, y1})
                for (const double z : {z0, z1}) {
                    double u = 0.0, v = 0.0;
                    ElSLib::Parameters(plane, gp_Pnt(x, y, z), u, v);
                    u0 = first ? u : std::min(u0, u);
                    u1 = first ? u : std::max(u1, u);
                    v0 = first ? v : std::min(v0, v);
                    v1 = first ? v : std::max(v1, v);
                    first = false;
                }
        const double margin = 1.0 + 0.1 * std::max(u1 - u0, v1 - v0);
        const TopoDS_Face tool =
            BRepBuilderAPI_MakeFace(plane, u0 - margin, u1 + margin, v0 - margin, v1 + margin).Face();
        QymShapeList shells;
        for (TopExp_Explorer ex(body.shape, TopAbs_SHELL); ex.More(); ex.Next())
            shells.Append(ex.Current());
        QymShapeList tools;
        tools.Append(tool);
        BRepAlgoAPI_Splitter split;
        split.SetNonDestructive(true);
        split.SetArguments(shells);
        split.SetTools(tools);
        qym_configure(split, *cx);
        split.Build();
        if (split.HasErrors() || split.Shape().IsNull())
            return qym_fault("split faces/build", "the faces could not be split along the plane");
        // a plane that misses the body would "succeed" splitting nothing
        if (count_faces(split.Shape()) <= count_faces(body.shape))
            return qym_refuse(QymReason::PlaneCrossesNoFace, "split faces/plane",
                              "the plane crosses no face of the body");
        // each solid closed again of its shells as split; a body of no solid is its shells
        BRep_Builder builder;
        TopoDS_Compound made;
        builder.MakeCompound(made);
        bool solids = false;
        for (TopExp_Explorer ex(body.shape, TopAbs_SOLID); ex.More(); ex.Next()) {
            TopoDS_Solid solid;
            builder.MakeSolid(solid);
            // the history of the splitter keeps faces, not shells (a shell asked for its images has none): each
            // shell is laid again of the images of its faces, a face the plane misses as it was
            for (TopExp_Explorer sh(ex.Current(), TopAbs_SHELL); sh.More(); sh.Next()) {
                TopoDS_Shell shell;
                builder.MakeShell(shell);
                for (TopExp_Explorer fc(sh.Current(), TopAbs_FACE); fc.More(); fc.Next()) {
                    const NCollection_List<TopoDS_Shape>& into = split.Modified(fc.Current());
                    if (into.IsEmpty()) {
                        if (!split.IsDeleted(fc.Current())) builder.Add(shell, fc.Current());
                        continue;
                    }
                    // the history turns each image as its face lies in the solid
                    for (NCollection_List<TopoDS_Shape>::Iterator it(into); it.More(); it.Next())
                        builder.Add(shell, it.Value());
                }
                shell.Closed(BRep_Tool::IsClosed(shell));
                builder.Add(solid, shell);
            }
            builder.Add(made, solid);
            solids = true;
        }
        const TopoDS_Shape result = solids ? TopoDS_Shape(made) : split.Shape();
        QymBuilderHistory history(split);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "split faces"});
        return qym_hand_out(qym_result(history, result, spec), out, "split faces/result");
    });
}

// --- a sheet trimmed -------------------------------------------------------------------------------------------------

/// The pieces of a cut sheet: connected groups of faces, a face joined to another across an edge they share unless the
/// edge lies on the tool. After the split the pieces on either side still share the edge of the cut, and counting them
/// one piece through it splits nothing.
struct Pieces {
    std::vector<TopoDS_Shape> faces;
    std::vector<size_t> parent;
    size_t root(size_t x) {
        while (parent[x] != x) {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        return x;
    }
};

static Pieces pieces_of(const TopoDS_Shape& cut, const TopoDS_Shape& tool, double same_point) {
    Pieces p;
    for (TopExp_Explorer ex(cut, TopAbs_FACE); ex.More(); ex.Next()) p.faces.push_back(ex.Current());
    p.parent.resize(p.faces.size());
    for (size_t i = 0; i < p.faces.size(); ++i) p.parent[i] = i;
    QymShapeIndex edges;
    TopExp::MapShapes(cut, TopAbs_EDGE, edges);
    std::map<int, size_t> first_face;  // an edge -> the first face met on it
    std::map<int, bool> on_tool;
    for (size_t i = 0; i < p.faces.size(); ++i) {
        for (TopExp_Explorer ex(p.faces[i], TopAbs_EDGE); ex.More(); ex.Next()) {
            const int e = edges.FindIndex(ex.Current());
            auto told = on_tool.find(e);
            if (told == on_tool.end()) {
                const BRepExtrema_DistShapeShape d(ex.Current(), tool);
                told = on_tool.emplace(e, d.IsDone() && d.NbSolution() > 0 && d.Value() < same_point).first;
            }
            if (told->second) continue;  // the edge of the cut: pieces do not grow together across it
            const auto met = first_face.find(e);
            if (met == first_face.end()) {
                first_face[e] = i;
                continue;
            }
            const size_t a = p.root(met->second);
            const size_t b = p.root(i);
            if (a != b) p.parent[a] = b;
        }
    }
    return p;
}

/// TRIM A SHEET WITH ANOTHER SHAPE: the sheet is cut along their intersection and the piece nearest the point `keep`
/// remains. A point, not a piece number: the number belongs to today's walk and points elsewhere after an edit, while
/// "the piece nearest this place" answers as it did. A piece is a connected group of faces: a trimmed outline of five
/// faces stays one piece.
extern "C" QymStatus qym_build_trim(const QymContext* cx, const QymTrimAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("trim", [&]() -> QymStatus {
        const QymStatus need = qym_need("trim", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "trim");
        if (!qym_alive(ask->tool)) return qym_not_held(QymInput::Tool, "trim");
        // handed as held: the splitter is non-destructive (`qym_boolean_many`)
        const QymShape& body = *ask->source;
        const QymShape& tool = *ask->tool;
        QymShapeList args;
        QymShapeList tools;
        args.Append(body.shape);
        tools.Append(tool.shape);
        BRepAlgoAPI_Splitter algo;
        if (!qym_boolean_many(algo, *cx, args, tools, QymGaps::Kept) || algo.HasErrors())
            return qym_fault("trim/cut", "the body could not be cut with this tool");
        const double same_point = cx->tolerances.same_point;
        Pieces p = pieces_of(algo.Shape(), tool.shape, same_point);
        if (p.faces.size() < 2)
            return qym_refuse(QymReason::TrimDividesNothing, "trim/cut", "the tool does not divide the body");
        const TopoDS_Vertex want = BRepBuilderAPI_MakeVertex(qym_pnt(ask->keep)).Vertex();
        std::map<size_t, double> nearest;  // a piece -> the distance from the point to its nearest face
        for (size_t i = 0; i < p.faces.size(); ++i) {
            const BRepExtrema_DistShapeShape d(p.faces[i], want);
            if (!d.IsDone() || d.NbSolution() < 1) continue;
            const size_t r = p.root(i);
            const auto at = nearest.find(r);
            if (at == nearest.end() || d.Value() < at->second) nearest[r] = d.Value();
        }
        if (nearest.empty())
            return qym_refuse(QymReason::TrimKeepsNothing, "trim/keep", "no piece lies on the side asked to be kept");
        size_t keep = nearest.begin()->first;
        for (const auto& [root, d] : nearest)
            if (d < nearest[keep]) keep = root;
        BRep_Builder bb;
        TopoDS_Shell shell;
        bb.MakeShell(shell);
        int kept = 0;
        int dropped = 0;
        for (size_t i = 0; i < p.faces.size(); ++i) {
            if (p.root(i) == keep) {
                bb.Add(shell, p.faces[i]);
                ++kept;
            } else {
                ++dropped;
            }
        }
        // nothing trimmed is a refusal too: a step that "succeeded" and changed nothing is worse than a red one
        if (kept == 0)
            return qym_refuse(QymReason::TrimKeepsNothing, "trim/keep", "the side asked to be kept is empty");
        if (dropped == 0) return qym_refuse(QymReason::TrimDividesNothing, "trim/keep", "the tool cut nothing away");
        QymBuilderHistory history(algo);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "trim/sheet"});
        std::unique_ptr<QymShape> made = qym_result(history, shell, spec);
        if (!made) return qym_refuse(QymReason::TrimKeepsNothing, "trim/keep", "the piece kept is empty");
        // AN EDGE OF THE CUT lies on the tool, and the face of the tool it lies on is beside it. Measured: a copy of a
        // face trimmed across held 2 of its 4 edges on positional numbers without it.
        QymShapeIndex kept_edges;
        TopExp::MapShapes(made->shape, TopAbs_EDGE, kept_edges);
        for (int i = 1; i <= kept_edges.Extent(); ++i) {
            const TopoDS_Shape& e = kept_edges(i);
            if (made->beside.IsBound(e)) continue;
            for (TopExp_Explorer fx(tool.shape, TopAbs_FACE); fx.More(); fx.Next()) {
                const QymLabel* label = tool.faces.Seek(fx.Current());
                if (label == nullptr) continue;
                const BRepExtrema_DistShapeShape d(e, fx.Current());
                if (d.IsDone() && d.NbSolution() > 0 && d.Value() < same_point) {
                    made->beside.Bind(e, *label);
                    break;
                }
            }
        }
        return qym_hand_out(std::move(made), out, "trim/result");
    });
}
