// THE MERGING OF FACES ON ONE SURFACE AND EDGES ON ONE LINE: `qym_merge_same_domain`, the one door every monolith
// (`qym_unify`, here) and the gluing of the pieces of a face cut opposite its seam (`blend_seams.cpp`) merge through,
// and the monolith after a boolean with its labels carried through the merging.

#include "naming.hpp"

#include <BRepBuilderAPI_Copy.hxx>
#include <BRep_Tool.hxx>
#include <Geom2d_Curve.hxx>
#include <Geom_Surface.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>

#include <optional>

namespace {

/// THE MERGING TOLERANCE of a monolith, linear (mm) and angular (rad): real models carry about 1e-5 of noise
/// (snapping to the tessellation, dragged heights) - "nearly coplanar" walls would not merge, the body was fractured by
/// seams and fillets died. 1e-4 is an order of magnitude below any design intent, so only noise merges.
constexpr double QYM_UNIFY_TOLERANCE = 1e-4;

/// THE EDGES A MERGE LEAVES STANDING OF ITSELF: an edge where a surface that is not periodic in that direction comes
/// round to meet itself - the two ends of its parameters at one place, as the free surface of a rounding of the
/// ellipse where a plane cuts a cylinder. A body split across such a surface keeps two faces on it, at the two ends of
/// its parameters, meeting along that edge; merged, they make one face spanning the whole range, the span of the other
/// piece included, which no orientation fits, and the heal widens its edges to 0.1159 mm (measured: a rounding of
/// R2.83 of that ellipse split by a plane through the axis).
QymShapeSet closing_unperiodic(const TopoDS_Shape& in) {
    QymShapeAncestors e2f;
    TopExp::MapShapesAndAncestors(in, TopAbs_EDGE, TopAbs_FACE, e2f);
    QymShapeSet kept;
    for (int i = 1; i <= e2f.Extent(); ++i) {
        const TopoDS_Edge edge = TopoDS::Edge(e2f.FindKey(i));
        for (QymShapeList::Iterator it(e2f.FindFromIndex(i)); it.More(); it.Next()) {
            const TopoDS_Face face = TopoDS::Face(it.Value());
            if (!BRep_Tool::IsClosed(edge, face)) continue;
            const occ::handle<Geom_Surface> surface = BRep_Tool::Surface(face);
            if (surface.IsNull()) continue;
            // the direction the edge closes: the coordinate its two traces on the face stand apart in
            double first = 0.0;
            double last = 0.0;
            const occ::handle<Geom2d_Curve> one = BRep_Tool::CurveOnSurface(edge, face, first, last);
            const occ::handle<Geom2d_Curve> two =
                BRep_Tool::CurveOnSurface(TopoDS::Edge(edge.Reversed()), face, first, last);
            if (one.IsNull() || two.IsNull()) continue;
            const double middle = 0.5 * (first + last);
            const gp_Pnt2d a = one->Value(middle);
            const gp_Pnt2d b = two->Value(middle);
            const bool across_u = std::abs(a.X() - b.X()) >= std::abs(a.Y() - b.Y());
            if (across_u ? !surface->IsUPeriodic() : !surface->IsVPeriodic()) kept.Add(edge);
        }
    }
    return kept;
}

/// The records of the pieces of a split: which face a piece is a piece of, and its place among the pieces.
struct QymSplits {
    QymLabels of;
    QymPlaces index;
};

/// THE RECORDS OF THE PIECES OF A SPLIT carried through the merging of a monolith: a piece the merging rebuilt - its
/// neighbour merged, an edge of it joined - is still that piece of that face, at that place. A merged face keeps the
/// record of the one source whose label it wears (`after`), the winner of `qym_label_wins`, so the record and the label
/// tell one face; a source that lost the label hands no record on. Left on the faces as they were before, a rebuilt
/// piece kept only its Positional number: measured on a pattern of three copies of a shelled ring turned about an axis
/// across it, 12 faces of the union were named by where they lie. The faces are walked in the order of `in`.
QymSplits qym_splits_through(QymHistory& history, const TopoDS_Shape& in, const QymShape& before,
                             const QymLabels& after) {
    QymSplits out;
    for (TopExp_Explorer ex(in, TopAbs_FACE); ex.More(); ex.Next()) {
        const QymLabel* of = before.split_of.Seek(ex.Current());
        const uint32_t* index = before.split_index.Seek(ex.Current());
        const QymLabel* own = before.faces.Seek(ex.Current());
        // a piece wears a number and takes its name from the record; a face wearing a name of the document is that
        // face, whatever record a merge before left on it: carried, the record renamed the wall of the earlier of two
        // bars united into a piece of the later one
        if (of == nullptr || index == nullptr || own == nullptr || own->kind == QymLabelKind::Named) continue;
        const auto bind = [&](const TopoDS_Shape& image) {
            const QymLabel* wears = after.Seek(image);
            if (wears == nullptr || !qym_same_label(*wears, *own) || out.of.IsBound(image)) return;
            out.of.Bind(image, *of);
            out.index.Bind(image, *index);
        };
        const QymShapeList& images = history.Modified(ex.Current());
        if (images.IsEmpty()) bind(ex.Current());
        for (QymShapeList::Iterator im(images); im.More(); im.Next()) bind(im.Value());
    }
    return out;
}

}  // namespace

occ::handle<ShapeUpgrade_UnifySameDomain> qym_merge_same_domain(const TopoDS_Shape& in, const QymShapeSet* keep) {
    occ::handle<ShapeUpgrade_UnifySameDomain> uni = new ShapeUpgrade_UnifySameDomain(in, true, true, false);
    QymShapeSet kept = closing_unperiodic(in);
    if (keep != nullptr)
        for (QymShapeSet::Iterator it(*keep); it.More(); it.Next()) kept.Add(it.Key());
    uni->KeepShapes(kept);
    uni->SetLinearTolerance(QYM_UNIFY_TOLERANCE);
    uni->SetAngularTolerance(QYM_UNIFY_TOLERANCE);
    uni->Build();
    return uni;
}

/// A MONOLITH: after a boolean, COPLANAR faces and COLLINEAR edges merged (`qym_merge_same_domain`). Without it
/// the seam left by a fuse or a cut keeps doubled edges, and the tools (chamfer, fillet, shell) see "two edges instead
/// of one" - the body becomes unusable. Labels are carried through the history of the merging by the one carrying of
/// the bridge; the Named labels of faces that gave way are recorded as absorbed. A merging that fails, or that leaves
/// a body not sound where the shape was sound, leaves the shape as it was, no worse than before; the failure is not the
/// operation's.
///
/// THE MERGING WORKS ON A COPY OF ITS OWN, its labels and the faces the operation made carried through the copy's
/// history: the result of a boolean shares the sub-shapes it did not touch with its operands, which are bodies held,
/// and the healing inside the merging writes into the edges it is handed - a ball of R4 cut out at a point of the
/// surface of a held ball of R10 lost the curve on its face of the degenerate edge of the held ball's pole
/// (`ShapeFix_ComposeShell` clears it in place), and every later boolean of the held ball came out empty. Merged the
/// same, that body came out not sound and of the whole small ball less (3920.71 for 4072.94 mm^3): the shape unmerged
/// stands.
void qym_unify(QymShape& q) {
    TopoDS_Shape merged;
    QymLabels faces;
    QymLabels edges;
    QymSplits splits;
    std::vector<QymAbsorbedRow> absorbed = q.absorbed;
    std::optional<QymShapeSet> fresh;
    QymLabels beside;
    const QymStatus done = qym_guarded("result/unify", [&]() -> QymStatus {
        // the copy, with its geometry, followed by its history from the shape as it stands: labels and the faces the
        // operation made are carried through it as through the merging
        BRepBuilderAPI_Copy copier(q.shape, true);
        const TopoDS_Shape copy = copier.Shape();
        QymBuilderHistory copied(copier);
        // the round faces of one surface laid on one first: the merging joins only faces on one surface object
        // whose lines run on across the edge between them (`naming_surfaces.cpp`)
        QymStatus said = qym_fault("result/unify", "the merging gave nothing");
        qym_round_faces_laid(copy, [&](const TopoDS_Shape& laid, QymHistory& relaid) {
            const occ::handle<ShapeUpgrade_UnifySameDomain> uni = qym_merge_same_domain(laid, nullptr);
            if (uni->Shape().IsNull()) return;
            // a merging that spoils a sound body is not taken: checked whole only where the merged one fails
            if (!qym_sound(uni->Shape(), QymParallel::Pool) && qym_sound(copy, QymParallel::Pool)) {
                said = qym_fault("result/unify", "the merging left a body that is not sound");
                return;
            }
            QymToolsHistory merging(uni->History());
            QymChainHistory then(relaid, merging);
            QymChainHistory history(copied, then);
            faces = qym_through_merge(history, q.shape, uni->Shape(), TopAbs_FACE, q.faces, &absorbed);
            edges = qym_through_merge(history, q.shape, uni->Shape(), TopAbs_EDGE, q.edges, nullptr);
            splits = qym_splits_through(history, q.shape, q, faces);
            qym_carry_beside(history, q, uni->Shape(), beside);
            if (q.fresh) {
                fresh.emplace();
                for (QymShapeSet::Iterator it(*q.fresh); it.More(); it.Next())
                    for (QymShapeList::Iterator im(history.Modified(it.Key())); im.More(); im.Next())
                        fresh->Add(im.Value());
            }
            merged = uni->Shape();
            said = qym_ok();
        });
        return said;
    });
    if (!qym_is_ok(done)) return;
    q.shape = merged;
    q.faces = faces;
    q.edges = edges;
    q.split_of = splits.of;
    q.split_index = splits.index;
    q.absorbed = absorbed;
    q.fresh = fresh;
    q.beside = beside;
    // the carrying binds the elements that merged away too: only what stands in the monolith keeps a label
    qym_keep_standing(q.shape, TopAbs_FACE, q.faces);
    qym_keep_standing(q.shape, TopAbs_EDGE, q.edges);
    qym_keep_standing(q.shape, TopAbs_FACE, q.split_of);
    qym_keep_standing(q.shape, TopAbs_FACE, q.split_index);
}
