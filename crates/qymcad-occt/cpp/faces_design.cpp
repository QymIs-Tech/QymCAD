// THE SURFACE LAYER: faces copied out of a body into a sheet of their own, a patch spanned over a chain of edges, faces
// of a body replaced by a sheet, and sheets stitched into one. A sheet taken from a body notes, for each free edge, the
// face that stood across it, so its edges can be named after the pair.

#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepAlgoAPI_Splitter.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_Copy.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakeSolid.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepBuilderAPI_Sewing.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepGProp.hxx>
#include <BRepLib.hxx>
#include <BRepOffsetAPI_MakeFilling.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepTools.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <GeomAPI_ProjectPointOnSurf.hxx>
#include <ShapeFix_Solid.hxx>
#include <TopExp.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shell.hxx>

#include "common.hpp"

/// The closed shell of a sewing made a solid, or null when it does not close into one.
static TopoDS_Shape solid_of_sewn(const TopoDS_Shape& sewn) {
    TopExp_Explorer shell(sewn, TopAbs_SHELL);
    if (!shell.More()) return TopoDS_Shape();
    ShapeFix_Solid fix;
    TopoDS_Shape solid = fix.SolidFromShell(TopoDS::Shell(shell.Current()));
    if (!solid.IsNull()) return solid;
    BRepBuilderAPI_MakeSolid closed(TopoDS::Shell(shell.Current()));
    return closed.IsDone() ? TopoDS_Shape(closed.Solid()) : TopoDS_Shape();
}

// --- faces copied ----------------------------------------------------------------------------------------------------

/// A COPY OF FACES AS A SHEET OF ITS OWN: the bridge from the parametric side into the surface layer. The faces are
/// copied, not reused: the same shape put into a new shell would carry an edit of the sheet into the body it came from,
/// past the timeline. Each copy is an `Instance` after the face it was taken from.
extern "C" QymStatus qym_build_copy_faces(const QymContext* cx, const QymFaceSetAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("copy faces", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("copy faces", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "copy faces");
        if (!qym_slice_ok(ask->faces)) return qym_fault("copy faces", "null list of faces");
        if (ask->faces.len == 0) return qym_nothing_named(QymNamed::Faces, "copy faces");
        // the body is only read: every face is copied with its surface
        const QymShape& body = *ask->source;
        const QymByName by = qym_find_by_name(body, TopAbs_FACE, ask->faces);
        const QymLostFacts lost = by.lost;
        const std::vector<TopoDS_Shape> found = qym_elements_of(by);
        if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "copy faces/faces");
        BRep_Builder bb;
        TopoDS_Shell shell;
        bb.MakeShell(shell);
        QymLabels faces;
        QymLabels beside;
        for (const TopoDS_Shape& f : found) {
            BRepBuilderAPI_Copy copier(f);
            const TopoDS_Shape copy = copier.Shape();
            if (copy.IsNull()) continue;
            bb.Add(shell, copy);
            const QymLabel* label = body.faces.Seek(f);
            if (label != nullptr) faces.Bind(copy, qym_role_after(QymFaceRole::Instance, 0, 0, label->name));
            QymBuilderHistory copied(copier);
            qym_note_beside(body, f, copied, beside);
        }
        // the edges are numbered by the door and named after the faces beside them
        std::unique_ptr<QymShape> made = qym_born(shell, [&](QymShape& q, QymCounters&) {
            q.faces = faces;
            q.beside = beside;
        });
        return qym_hand_out(std::move(made), out, "copy faces/result");
    });
}

// --- a patch ---------------------------------------------------------------------------------------------------------

/// The largest face of `body` beside the edge at `at` in `e2f` among those carrying a label, or null: the face the
/// shape is continued from, the one a tangent patch takes for its support, a choice that does not move from rebuild to
/// rebuild ("whichever comes first" did, and one patch came out flat one time and bulged the next).
static const TopoDS_Shape* largest_beside(const QymShape& body, const TopTools_IndexedDataMapOfShapeListOfShape& e2f,
                                          int at, bool labelled_only) {
    const TopoDS_Shape* best = nullptr;
    double area = -1.0;
    for (TopTools_ListIteratorOfListOfShape it(e2f.FindFromIndex(at)); it.More(); it.Next()) {
        if (labelled_only && !body.faces.IsBound(it.Value())) continue;
        GProp_GProps props;
        BRepGProp::SurfaceProperties(it.Value(), props);
        if (props.Mass() <= area) continue;
        area = props.Mass();
        best = &it.Value();
    }
    return best;
}

/// PATCH: A SURFACE SPANNED OVER A CHAIN OF EDGES - the first tool of the layer that makes a shape the body did not
/// have. The edges set the boundary and the filling looks for the surface of least curvature resting on it; an open
/// chain is spanned too (a piece of a dome over three edges). Tangency is to a face, not a wish: the largest face
/// beside each edge is the support (G1); with position only, C0.
extern "C" QymStatus qym_build_patch(const QymContext* cx, const QymPatchAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("patch", [&]() -> QymStatus {
        const QymStatus need = qym_need("patch", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "patch");
        if (!qym_slice_ok(ask->edges)) return qym_fault("patch", "null list of edges");
        if (ask->edges.len == 0) return qym_nothing_named(QymNamed::BoundaryEdges, "patch");
        const QymShape body = qym_own_copy(*ask->source);
        const QymByName by = qym_find_by_name(body, TopAbs_EDGE, ask->edges);
        const QymLostFacts lost = by.lost;
        const std::vector<TopoDS_Shape> found = qym_elements_of(by);
        if (found.empty()) return qym_names_lost(QymReason::EdgesNotFound, lost, "patch/edges");
        TopTools_IndexedDataMapOfShapeListOfShape e2f;
        TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, e2f);
        BRepOffsetAPI_MakeFilling filling;
        for (const TopoDS_Shape& e : found) {
            const int at = e2f.FindIndex(e);
            const TopoDS_Shape* support = nullptr;
            if (ask->continuity == QymContinuity::Tangent && at >= 1) support = largest_beside(body, e2f, at, false);
            if (support != nullptr)
                filling.Add(TopoDS::Edge(e), TopoDS::Face(*support), GeomAbs_G1);
            else
                filling.Add(TopoDS::Edge(e), GeomAbs_C0);
        }
        // one edge bounds no patch - unless it is closed: the rim of a hole is a whole circle
        const bool ring = found.size() == 1 && BRep_Tool::IsClosed(TopoDS::Edge(found.front()));
        if (found.size() < 2 && !ring) {
            QymReasonFacts facts = qym_facts();
            facts.patch_boundary_open.found = static_cast<uint32_t>(found.size());
            facts.patch_boundary_open.asked = static_cast<uint32_t>(ask->edges.len);
            return qym_refuse_with(QymReason::PatchBoundaryOpen, facts, "patch/boundary", "one edge bounds no patch");
        }
        filling.Build();
        const bool filled = filling.IsDone() && !filling.Shape().IsNull();
        TopoDS_Shape face = filled ? filling.Shape() : TopoDS_Shape();
        // a closed flat edge the filling does not take is spanned by the plane it lies in: the disc over a circle
        if (face.IsNull() && ring) {
            BRepBuilderAPI_MakeFace disc(BRepBuilderAPI_MakeWire(TopoDS::Edge(found.front())).Wire(), Standard_True);
            if (disc.IsDone()) face = disc.Face();
        }
        if (face.IsNull()) return qym_refuse(QymReason::PatchNotBuilt, "patch/build", "no face spans these edges");
        // the face beside each edge of the patch, by what the filling made of each boundary edge, or the boundary edge
        // itself where the patch is a plane spanned on a closed edge
        QymBuilderHistory made_by(filling);
        std::unique_ptr<QymShape> made = qym_born(face, [&](QymShape& q, QymCounters&) {
            TopTools_IndexedMapOfShape faces;
            TopExp::MapShapes(q.shape, TopAbs_FACE, faces);
            for (int i = 1; i <= faces.Extent(); ++i) q.faces.Bind(faces(i), qym_role(QymFaceRole::Patch, 0, 0));
            TopTools_IndexedMapOfShape kept;
            TopExp::MapShapes(q.shape, TopAbs_EDGE, kept);
            for (const TopoDS_Shape& b : found) {
                const int at = e2f.FindIndex(b);
                if (at < 1) continue;
                const TopoDS_Shape* across = largest_beside(body, e2f, at, true);
                if (across == nullptr) continue;
                const QymLabel label = body.faces.Find(*across);
                TopTools_ListOfShape images;
                if (filled) images = made_by.Generated(b);
                if (images.IsEmpty() && kept.Contains(b)) images.Append(b);
                for (TopTools_ListIteratorOfListOfShape it(images); it.More(); it.Next())
                    if (kept.Contains(it.Value()) && !q.beside.IsBound(it.Value())) q.beside.Bind(it.Value(), label);
            }
        });
        return qym_hand_out(std::move(made), out, "patch/result");
    });
}

// --- faces replaced --------------------------------------------------------------------------------------------------

/// REPLACE ONE FACE WITH A SHEET THAT DOES NOT MEET ITS EDGES: the neighbours reach the sheet. The body is grown out of
/// the face along its normal far past the sheet, cut by the sheet carried on past its edges, and what lies on the
/// body's side of it is kept: a top replaced by a sheet lifted 5 makes the block 5 taller, one sunk 3 into it 3 lower.
/// Null when it is not one face and one sheet face, or the cut leaves no sound solid.
static std::unique_ptr<QymShape> replace_by_reaching(const QymContext& cx, const QymShape& base,
                                                     const TopoDS_Face& face, const QymShape& surface) {
    TopoDS_Face sheet;
    int sheets = 0;
    for (TopExp_Explorer ex(surface.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        sheet = TopoDS::Face(ex.Current());
        ++sheets;
    }
    if (sheets != 1) return nullptr;
    const QymFaceMiddle at = qym_face_middle(face);
    if (!at.has_normal()) return nullptr;
    const gp_Pnt middle = at.point;
    const gp_Vec way_out = at.normal;
    Bnd_Box box;
    BRepBndLib::Add(base.shape, box);
    BRepBndLib::Add(surface.shape, box);
    const double far_off = 2.0 * std::sqrt(box.SquareExtent()) + 1.0;  // not `far`: a macro of the Windows headers
    BRepPrimAPI_MakePrism prism(face, way_out.Multiplied(far_off));
    if (!prism.IsDone()) return nullptr;
    BRepAlgoAPI_Fuse grow;
    if (!qym_boolean(grow, cx, base.shape, prism.Shape())) return nullptr;
    TopoDS_Face reach;
    BRepLib::ExtendFace(sheet, far_off, Standard_True, Standard_True, Standard_True, Standard_True, reach);
    if (reach.IsNull()) return nullptr;
    BRepAlgoAPI_Splitter cut;
    TopTools_ListOfShape args;
    TopTools_ListOfShape tools;
    args.Append(grow.Shape());
    tools.Append(reach);
    if (!qym_boolean_many(cut, cx, args, tools)) return nullptr;
    // the pieces on the body's side of the sheet: their middle lies against the way out
    GeomAPI_ProjectPointOnSurf onto(middle, BRep_Tool::Surface(reach));
    TopTools_ListOfShape kept;
    for (TopExp_Explorer ex(cut.Shape(), TopAbs_SOLID); ex.More(); ex.Next()) {
        GProp_GProps props;
        BRepGProp::VolumeProperties(ex.Current(), props);
        const gp_Pnt centre = props.CentreOfMass();
        onto.Perform(centre);
        if (onto.NbPoints() == 0) continue;
        if (gp_Vec(onto.NearestPoint(), centre).Dot(way_out) < 0.0) kept.Append(ex.Current());
    }
    if (kept.IsEmpty()) return nullptr;
    // pieces the sheet parted on the kept side belong together
    BRepAlgoAPI_Fuse join;
    TopoDS_Shape result = kept.First();
    const bool joined = kept.Extent() > 1;
    if (joined) {
        TopTools_ListOfShape first;
        first.Append(kept.First());
        kept.RemoveFirst();
        if (!qym_boolean_many(join, cx, first, kept)) return nullptr;
        result = join.Shape();
    }
    if (!BRepCheck_Analyzer(result).IsValid()) return nullptr;
    // every element standing on one of the base takes its label through the growing, the cut and the join - but the
    // face replaced, which the sheet stands for now; the face on the sheet takes the sheet's label
    QymShape base_kept(base);
    base_kept.faces.UnBind(face);
    QymBuilderHistory grown(grow);
    QymBuilderHistory parted(cut);
    QymBuilderHistory pieced(join);
    QymChainHistory grown_parted(grown, parted);
    QymChainHistory all_of_it(grown_parted, pieced);
    QymHistory& history = joined ? static_cast<QymHistory&>(all_of_it) : static_cast<QymHistory&>(grown_parted);
    const QymLabel* sheet_label = surface.faces.Seek(sheet);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&base_kept, QymCarry::Everything, "replace faces"});
    spec.recipe = [&](QymShape& q, QymCounters&) {
        if (sheet_label == nullptr || !qym_label_is_recipe(*sheet_label)) return;
        TopTools_ListOfShape now;
        for (TopTools_ListIteratorOfListOfShape it(cut.Modified(reach)); it.More(); it.Next()) {
            const TopTools_ListOfShape none;
            const TopTools_ListOfShape& again = joined ? join.Modified(it.Value()) : none;
            if (again.IsEmpty())
                now.Append(it.Value());
            else
                for (TopTools_ListIteratorOfListOfShape k(again); k.More(); k.Next()) now.Append(k.Value());
        }
        TopTools_IndexedMapOfShape standing;
        TopExp::MapShapes(result, TopAbs_FACE, standing);
        for (TopTools_ListIteratorOfListOfShape it(now); it.More(); it.Next()) {
            const int at = standing.FindIndex(it.Value());
            if (at >= 1 && !q.faces.IsBound(standing(at))) q.faces.Bind(standing(at), *sheet_label);
        }
    };
    return qym_result(history, result, spec);
}

/// REPLACE FACES OF A SOLID WITH A SHEET: where the surface layer joins the timeline - take a face off, edit it apart,
/// put it back. A shell is sewn of the faces kept and the faces of the sheet within the context's weld and closed into
/// a solid. Free edges left after the sewing are the sign the sheet did not close the opening, and their count is the
/// answer a person needs: an end face's ring replaced by a cap over the whole opening leaves boundaries that do not
/// match. One face and a sheet off its edges are tried by reaching first.
extern "C" QymStatus qym_build_replace_faces(const QymContext* cx, const QymReplaceAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("replace faces", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("replace faces", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "replace faces");
        if (!qym_alive(ask->surface)) return qym_not_held(QymInput::Surface, "replace faces");
        if (!qym_slice_ok(ask->faces)) return qym_fault("replace faces", "null list of faces");
        if (ask->faces.len == 0) return qym_nothing_named(QymNamed::Faces, "replace faces");
        const QymShape base = qym_own_copy(*ask->source);
        const QymShape surface = qym_own_copy(*ask->surface);
        const QymByName by = qym_find_by_name(base, TopAbs_FACE, ask->faces);
        const QymLostFacts lost = by.lost;
        const std::vector<TopoDS_Shape> found = qym_elements_of(by);
        if (found.empty()) return qym_names_lost(QymReason::FacesNotFound, lost, "replace faces/faces");
        TopTools_MapOfShape replaced;
        for (const TopoDS_Shape& f : found) replaced.Add(f);
        BRepBuilderAPI_Sewing sew(cx->tolerances.weld);
        // the labels of the faces kept; a face replaced leaves with its label, which the sheet does not inherit
        QymShape base_kept(base);
        int kept = 0;
        TopTools_IndexedMapOfShape faces;
        TopExp::MapShapes(base.shape, TopAbs_FACE, faces);
        for (int i = 1; i <= faces.Extent(); ++i) {
            if (replaced.Contains(faces(i))) {
                base_kept.faces.UnBind(faces(i));
                continue;
            }
            sew.Add(faces(i));
            ++kept;
        }
        if (kept == 0) return qym_fault("replace faces", "every face of the body is asked to be replaced");
        for (TopExp_Explorer ex(surface.shape, TopAbs_FACE); ex.More(); ex.Next()) sew.Add(ex.Current());
        sew.Perform();
        const TopoDS_Shape sewn = sew.SewedShape();
        if (sewn.IsNull()) return qym_fault("replace faces/sew", "the sewing returned nothing");
        if (sew.NbFreeEdges() != 0) {
            if (found.size() == 1) {
                std::unique_ptr<QymShape> reached =
                    replace_by_reaching(*cx, base, TopoDS::Face(found.front()), surface);
                if (reached) return qym_hand_out(std::move(reached), out, "replace faces/result");
            }
            QymReasonFacts facts = qym_facts();
            facts.surface_does_not_close.free = static_cast<uint32_t>(sew.NbFreeEdges());
            return qym_refuse_with(QymReason::SurfaceDoesNotClose, facts, "replace faces/sew",
                                   "edges were left free after the sewing");
        }
        const TopoDS_Shape solid = solid_of_sewn(sewn);
        if (solid.IsNull()) return qym_fault("replace faces/solid", "the sewn shell did not close into a solid");
        // the faces kept and the sheet's go through what the sewing made of them; the faces replaced were never sewn
        QymSewingHistory history(sew);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{&base_kept, QymCarry::Everything, "replace faces"});
        spec.operands.push_back(QymOperand{&surface, QymCarry::RecipeOnly, "replace faces/surface"});
        return qym_hand_out(qym_result(history, solid, spec), out, "replace faces/result");
    });
}

// --- sheets stitched -------------------------------------------------------------------------------------------------

/// SEW SEVERAL SHEETS INTO ONE: a surface is rarely born whole, and as separate shapes the pieces can neither be worked
/// on as one surface nor given a thickness (each would become a plate of its own). Whether anything was sewn is asked
/// of the sewing (`NbContigousEdges`): sheets that do not touch come back as a compound of two islands, formally a
/// result, in substance the same two sheets. Closed with no free edge, it is a solid.
extern "C" QymStatus qym_build_stitch(const QymContext* cx, const QymStitchAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("stitch", [&]() -> QymStatus {
        const QymStatus need = qym_need("stitch", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_slice_ok(ask->sheets)) return qym_fault("stitch", "null list of sheets");
        if (ask->sheets.len == 0) return qym_nothing_named(QymNamed::Sheets, "stitch");
        for (const QymShape* sheet : qym_items(ask->sheets))
            if (!qym_alive(sheet)) return qym_not_held(QymInput::Sheet, "stitch");
        if (!(ask->gap > 0.0)) return qym_not_above_zero(QymSizeName::Distance, "stitch");
        if (ask->sheets.len < 2)
            return qym_refuse(QymReason::StitchNothingJoined, "stitch", "one sheet has nothing to be sewn to");
        std::vector<QymShape> sheets;
        sheets.reserve(ask->sheets.len);
        for (const QymShape* sheet : qym_items(ask->sheets)) sheets.push_back(qym_own_copy(*sheet));
        BRepBuilderAPI_Sewing sew(ask->gap);
        for (const QymShape& sheet : sheets)
            for (TopExp_Explorer ex(sheet.shape, TopAbs_FACE); ex.More(); ex.Next()) sew.Add(ex.Current());
        sew.Perform();
        TopoDS_Shape shape = sew.SewedShape();
        if (shape.IsNull() || sew.NbContigousEdges() == 0)
            return qym_refuse(QymReason::StitchNothingJoined, "stitch", "no edge of one sheet met an edge of another");
        if (sew.NbFreeEdges() == 0) {
            const TopoDS_Shape solid = solid_of_sewn(shape);
            if (!solid.IsNull()) shape = solid;
        }
        // the first sheet gives every label; the others their names and roles, so "face 1" of two sheets does not
        // become one label over two faces
        QymSewingHistory history(sew);
        QymResultSpec spec;
        for (size_t i = 0; i < sheets.size(); ++i)
            spec.operands.push_back(
                QymOperand{&sheets[i], i == 0 ? QymCarry::Everything : QymCarry::RecipeOnly, "stitch"});
        return qym_hand_out(qym_result(history, shape, spec), out, "stitch/result");
    });
}
