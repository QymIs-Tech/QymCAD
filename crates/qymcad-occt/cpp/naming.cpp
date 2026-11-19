// THE DOOR A RESULT IS NAMED THROUGH: the labels of every face and edge of a shape an algorithm made carried through
// its history (`qym_result`), the labels of a shape no history leads to (`qym_born`), and the faces beside the free
// edges of a sheet cut out of a body (`qym_note_beside`); then the entries the Rust naming reads and writes through:
// the facts of one walk of a shape, the sides of the pieces of split faces, labels replaced, and one label per edge.

#include "naming.hpp"

#include <BRepAdaptor_Surface.hxx>
#include <BRepGProp.hxx>
#include <BRepGProp_Face.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <Geom2d_Curve.hxx>
#include <Geom_Curve.hxx>
#include <Geom_Surface.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <TopExp.hxx>
#include <TopoDS.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_IndexedMapOfShape.hxx>

#include <algorithm>
#include <map>
#include <set>


namespace {

/// THE MERGING TOLERANCE of a monolith, linear (mm) and angular (rad): real models carry about 1e-5 of noise
/// (snapping to the tessellation, dragged heights) - "nearly coplanar" walls would not merge, the body was fractured by
/// seams and fillets died. 1e-4 is an order of magnitude below any design intent, so only noise merges.
constexpr double QYM_UNIFY_TOLERANCE = 1e-4;

/// The fields of a label its kind reads, the others zero: two labels `qym_same_label` calls one have one key.
struct QymLabelKey {
    uint32_t kind;
    uint32_t role;
    uint32_t index;
    uint32_t piece;
    uint32_t source;
    uint64_t name;
};

QymLabelKey qym_key_of(const QymLabel& l) noexcept {
    QymLabelKey key{static_cast<uint32_t>(l.kind), 0, 0, 0, 0, 0};
    switch (l.kind) {
        case QymLabelKind::Positional: key.index = l.index; break;
        case QymLabelKind::Named: key.name = l.name.bits; break;
        case QymLabelKind::Role:
            key.role = static_cast<uint32_t>(l.role);
            key.index = l.index;
            key.piece = l.piece;
            key.source = static_cast<uint32_t>(l.source);
            key.name = l.name.bits;
            break;
    }
    return key;
}

/// An order of labels consistent with `qym_same_label`, so a label can key a map.
struct QymLabelLess {
    bool operator()(const QymLabel& a, const QymLabel& b) const noexcept {
        const QymLabelKey x = qym_key_of(a);
        const QymLabelKey y = qym_key_of(b);
        if (x.kind != y.kind) return x.kind < y.kind;
        if (x.name != y.name) return x.name < y.name;
        if (x.role != y.role) return x.role < y.role;
        if (x.index != y.index) return x.index < y.index;
        if (x.piece != y.piece) return x.piece < y.piece;
        return x.source < y.source;
    }
};

/// THE RECORD OF THE LABELS ALREADY TAKEN in one result: every label bound in it, and the first element bound under
/// each. A label is an address: two elements of one body sharing one are indistinguishable, and a reference to one of
/// them means both. Knowing that a label is taken is not enough - one has to know BY WHOM: an image may take the label
/// of ITS OWN source (that one has left the result), but not somebody else's.
struct QymTaken {
    std::set<QymLabel, QymLabelLess> taken;
    std::map<QymLabel, TopoDS_Shape, QymLabelLess> owner;
    /// Where a Named label that yielded in a merge is written; null where nobody keeps it.
    std::vector<QymAbsorbedRow>* absorbed = nullptr;
};

void qym_take(QymTaken& record, const QymLabel& label, const TopoDS_Shape& element) {
    record.taken.insert(label);
    record.owner.emplace(label, element);
}

/// Where the labels of one operand go and how: the labels of the result, its next Positional number, how the operand
/// gives its labels, the split records (faces only), the labels of generated faces (faces only), the taken record.
struct QymCarryInto {
    QymLabels& out;
    uint32_t& next;
    QymCarry carry;
    QymLabels* split_of;
    QymPlaces* split_index;
    const QymGenerated* generated;
    QymTaken& record;
};

/// TWO ELEMENTS BECAME ONE IN A MERGE - coplanar faces glued into a monolith, the two long sides of a strip taken out -
/// and the one image is already bound: the winner is chosen by the rule of every merge (`qym_label_wins`), not by the
/// order of the walk. A Named loser is not lost: written to the absorbed rows, a reference to it goes on finding the
/// face it became. Answers whether `id` took the image.
bool qym_merge_label(QymLabels& out, const TopoDS_Shape& image, const TopoDS_Shape& source, const QymLabel& id,
                     QymTaken& record) {
    const QymLabel have = out.Find(image);
    if (qym_same_label(have, id)) return false;
    // A LABEL ANOTHER ELEMENT ALREADY WEARS is not in the draw: its source also went on elsewhere - its first piece, or
    // itself unchanged - and one label is one element. Measured: without this, a pattern of a shelled revolve wore 119
    // names on 135 edges, and a box of a sample gave one edge the same vertex at both ends on a second rebuild. The
    // source itself is no other element: it is bound under its label before its images are asked, and it is what the
    // merged image replaces (a wall of a block merged with a wall of a boss lost the draw to the boss without this).
    const auto worn = record.owner.find(id);
    if (worn != record.owner.end() && !worn->second.IsSame(image) && !worn->second.IsSame(source)) {
        const QymLabel* there = out.Seek(worn->second);
        if (there != nullptr && qym_same_label(*there, id)) return false;
    }
    // a face of this very operation, told by its role, yields under the name its role gives: a wall of a tool merged
    // with a face of the body - measured on the filter of the examples, four walls of a cut of node 206 merged into the
    // walls of node 205 after a dimension edit, and with no record a rounding's picks on their edges were lost
    const auto note = [&](const QymLabel& loser, const QymLabel& winner) {
        if (record.absorbed != nullptr && loser.kind != QymLabelKind::Positional)
            record.absorbed->push_back(QymAbsorbedRow{loser, winner});
    };
    if (!qym_label_wins(id, have)) {
        note(id, have);
        return false;
    }
    note(have, id);
    out.ChangeFind(image) = id;
    qym_take(record, id, image);
    return true;
}

/// CARRY THE LABELS of type `type` of ONE OPERAND `from` onto the result through the history. It does NOT fill in the
/// unlabelled ones: the operation may have a second operand whose labels are just as legitimate.
void qym_carry_labels(QymHistory& history, const TopoDS_Shape& from, TopAbs_ShapeEnum type, const QymLabels& labels,
                      QymCarryInto& into) {
    for (TopExp_Explorer ex(from, type); ex.More(); ex.Next()) {
        const TopoDS_Shape& f = ex.Current();
        const QymLabel* found = labels.Seek(f);
        if (found == nullptr) continue;
        const QymLabel id = *found;
        // a Positional number means something only inside its own body: "face 1" of the base and "face 1" of the tool
        // are different faces, and carrying both would glue them into one label
        if (into.carry == QymCarry::RecipeOnly && !qym_label_is_recipe(id)) continue;
        const bool splits = into.split_of != nullptr && into.split_index != nullptr;
        if (!into.out.IsBound(f)) {
            // A FACE THAT SURVIVED UNCHANGED must be distinguishable too. A thread tool arrives as pieces of the
            // helical groove that share ONE label between them: the cut leaves their surfaces in the body as they are,
            // and without this check all twelve pieces carried the same label (measured).
            const auto own = into.record.owner.find(id);
            const bool mine = own == into.record.owner.end() || own->second.IsSame(f);
            const QymLabel use = mine ? id : qym_positional(into.next++);
            into.out.Bind(f, use);
            qym_take(into.record, use, f);
            if (!mine && splits) {
                into.split_of->Bind(f, id);
                into.split_index->Bind(f, static_cast<uint32_t>(into.split_index->Extent()) + 1);
            }
        }
        // A SPLIT (one source edge or face becoming several pieces): THE FIRST piece keeps the label and the rest get
        // FRESH ones. Otherwise every piece shares a label and selecting one catches its neighbours (in a monolith the
        // upper and lower segments of a vertical edge are DIFFERENT edges). The Modified order is deterministic, so the
        // labels stay stable across a change of parameters: the same topology gives the same split.
        uint32_t piece = 0;
        for (TopTools_ListIteratorOfListOfShape it(history.Modified(f)); it.More(); it.Next()) {
            const TopoDS_Shape image = it.Value();
            if (into.out.IsBound(image)) {
                if (qym_merge_label(into.out, image, f, id, into.record) && piece == 0) ++piece;
                continue;
            }
            // AN IMAGE REPLACES ITS OWN SOURCE, so the first piece takes its label without asking whether it is taken:
            // it is taken by exactly that source, which is no longer in the result. Taking SOMEBODY ELSE'S label is not
            // allowed - and that is what a thread did: sixteen pieces of the helical groove came from DIFFERENT faces
            // of the tool sharing one label, and all sixteen took it in the result (measured: 51 extra faces on one
            // body).
            const auto own = into.record.owner.find(id);
            const bool mine = own == into.record.owner.end() || own->second.IsSame(f);
            const QymLabel use = (piece == 0 && mine) ? id : qym_positional(into.next++);
            into.out.Bind(image, use);
            qym_take(into.record, use, image);
            // pieces from the second onwards (and anything that yielded another's label) become "piece k of face id"
            if (!qym_same_label(use, id) && splits) {
                into.split_of->Bind(image, id);
                into.split_index->Bind(image, piece + 1);
            }
            ++piece;
        }
        // A GENERATED face is NOT the source. In a shell it is the inner wall: taking the source's label made it
        // indistinguishable from its outer face, and a reference to an inner edge landed on the outer one. Where the
        // operation labels the generated face, that label is handed out; otherwise the image continues the source.
        QymLabel gid = id;
        if (into.generated != nullptr && *into.generated) {
            QymLabel made = qym_label_zero();
            if ((*into.generated)(id, made)) gid = made;
        }
        // A GENERATED ELEMENT TAKES THE SOURCE'S LABEL ONLY IF THE SOURCE GAVE IT UP. Shelling a through pocket: the
        // outer edge of the end face stays itself and keeps its label, while the inner one is born from it - and used
        // to take the very same label. On a real part 8 pairs of edges out of 24 stuck together this way.
        for (TopTools_ListIteratorOfListOfShape it(history.Generated(f)); it.More(); it.Next()) {
            if (into.out.IsBound(it.Value())) continue;
            const QymLabel use = into.record.taken.count(gid) != 0 ? qym_positional(into.next++) : gid;
            into.out.Bind(it.Value(), use);
            qym_take(into.record, use, it.Value());
        }
    }
}

/// The next free Positional number: Named and Role labels do not count towards it.
uint32_t qym_next_positional(const QymLabels& labels) noexcept {
    uint32_t most = 0;
    for (QymLabels::Iterator it(labels); it.More(); it.Next())
        if (it.Value().kind == QymLabelKind::Positional) most = std::max(most, it.Value().index);
    return most + 1;
}

/// THE NUMBERS START PAST EVERY NUMBER ALREADY GIVEN: a recipe may bind a Positional label of its source - a thickened
/// face is still itself - and a number handed out again would put two elements under one label.
void qym_after_the_recipe(const QymShape& q, QymCounters& next) noexcept {
    next.faces = std::max(next.faces, qym_next_positional(q.faces));
    next.edges = std::max(next.edges, qym_next_positional(q.edges));
}

/// Everything left unlabelled (the operation's new geometry) gets a Positional number, in the order of the shape.
void qym_fill_unlabelled(const TopoDS_Shape& res, TopAbs_ShapeEnum type, QymLabels& out, uint32_t& next) {
    for (TopExp_Explorer ex(res, type); ex.More(); ex.Next())
        if (!out.IsBound(ex.Current())) out.Bind(ex.Current(), qym_positional(next++));
}

/// Only the elements of type `type` that stand in `res` kept: the carrying binds a source element too, gone or not.
template <class Value>
void qym_keep_standing(const TopoDS_Shape& res, TopAbs_ShapeEnum type,
                       NCollection_DataMap<TopoDS_Shape, Value, TopTools_ShapeMapHasher>& records) {
    NCollection_DataMap<TopoDS_Shape, Value, TopTools_ShapeMapHasher> kept;
    for (TopExp_Explorer ex(res, type); ex.More(); ex.Next()) {
        const Value* value = records.Seek(ex.Current());
        if (value != nullptr && !kept.IsBound(ex.Current())) kept.Bind(ex.Current(), *value);
    }
    records = kept;
}

/// THE FACE BESIDE EACH FREE EDGE OF A SHEET, carried to the edges of the result made from it: a piece of an edge keeps
/// the face its whole stood against, an edge left as it was keeps its own.
void qym_carry_beside(QymHistory& history, const QymShape& source, const TopoDS_Shape& res, QymLabels& out) {
    if (source.beside.IsEmpty()) return;
    TopTools_IndexedMapOfShape kept;
    TopExp::MapShapes(res, TopAbs_EDGE, kept);
    for (QymLabels::Iterator it(source.beside); it.More(); it.Next()) {
        const TopTools_ListOfShape& pieces = history.Modified(it.Key());
        if (pieces.IsEmpty() && kept.Contains(it.Key()) && !out.IsBound(it.Key())) out.Bind(it.Key(), it.Value());
        for (TopTools_ListIteratorOfListOfShape pc(pieces); pc.More(); pc.Next())
            if (kept.Contains(pc.Value()) && !out.IsBound(pc.Value())) out.Bind(pc.Value(), it.Value());
    }
}

/// The labels of type `type` carried through the merging of a monolith, the new elements numbered.
QymLabels qym_through_merge(QymHistory& history, const TopoDS_Shape& in, const TopoDS_Shape& res, TopAbs_ShapeEnum type,
                            const QymLabels& labels, std::vector<QymAbsorbedRow>* absorbed) {
    QymLabels out;
    uint32_t next = qym_next_positional(labels);
    QymTaken record;
    record.absorbed = absorbed;
    QymCarryInto into{out, next, QymCarry::Everything, nullptr, nullptr, nullptr, record};
    qym_carry_labels(history, in, type, labels, into);
    qym_fill_unlabelled(res, type, out, next);
    return out;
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
        const TopTools_ListOfShape& images = history.Modified(ex.Current());
        if (images.IsEmpty()) bind(ex.Current());
        for (TopTools_ListIteratorOfListOfShape im(images); im.More(); im.Next()) bind(im.Value());
    }
    return out;
}

}  // namespace

/// A MONOLITH: after a boolean, COPLANAR faces and COLLINEAR edges merged (`qym_merge_same_domain`). Without it
/// the seam left by a fuse or a cut keeps doubled edges, and the tools (chamfer, fillet, shell) see "two edges instead
/// of one" - the body becomes unusable. Labels are carried through the history of the merging by the one carrying of
/// the bridge; the Named labels of faces that gave way are recorded as absorbed. A merging that fails leaves the shape
/// as it was, no worse than before; the failure is not the operation's.
void qym_unify(QymShape& q) {
    TopoDS_Shape merged;
    QymLabels faces;
    QymLabels edges;
    QymSplits splits;
    std::vector<QymAbsorbedRow> absorbed = q.absorbed;
    const QymStatus done = qym_guarded("result/unify", [&]() -> QymStatus {
        // the round faces of one surface laid on one first: the merging joins only faces on one surface object
        // whose lines run on across the edge between them (`naming_surfaces.cpp`)
        QymStatus said = qym_fault("result/unify", "the merging gave nothing");
        qym_round_faces_laid(q.shape, [&](const TopoDS_Shape& laid, QymHistory& relaid) {
            const Handle(ShapeUpgrade_UnifySameDomain) uni = qym_merge_same_domain(laid, nullptr);
            if (uni->Shape().IsNull()) return;
            QymToolsHistory merging(uni->History());
            QymChainHistory history(relaid, merging);
            faces = qym_through_merge(history, q.shape, uni->Shape(), TopAbs_FACE, q.faces, &absorbed);
            edges = qym_through_merge(history, q.shape, uni->Shape(), TopAbs_EDGE, q.edges, nullptr);
            splits = qym_splits_through(history, q.shape, q, faces);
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
    // the carrying binds the elements that merged away too: only what stands in the monolith keeps a label
    qym_keep_standing(q.shape, TopAbs_FACE, q.faces);
    qym_keep_standing(q.shape, TopAbs_EDGE, q.edges);
    qym_keep_standing(q.shape, TopAbs_FACE, q.split_of);
    qym_keep_standing(q.shape, TopAbs_FACE, q.split_index);
}

Handle(ShapeUpgrade_UnifySameDomain) qym_merge_same_domain(const TopoDS_Shape& in, const TopTools_MapOfShape* keep) {
    Handle(ShapeUpgrade_UnifySameDomain) uni = new ShapeUpgrade_UnifySameDomain(in, Standard_True, Standard_True,
                                                                                 Standard_False);
    if (keep != nullptr) uni->KeepShapes(*keep);
    uni->SetLinearTolerance(QYM_UNIFY_TOLERANCE);
    uni->SetAngularTolerance(QYM_UNIFY_TOLERANCE);
    uni->Build();
    return uni;
}

std::unique_ptr<QymShape> qym_result(QymHistory& history, const TopoDS_Shape& res, const QymResultSpec& spec) {
    if (res.IsNull() || spec.operands.empty()) return nullptr;
    for (const QymOperand& o : spec.operands)
        if (!qym_alive(o.body)) throw Standard_Failure("an operand of the result is not a live shape");
    auto q = std::make_unique<QymShape>();
    q->shape = res;
    // the counter of Positional numbers is kept by the body the operation works on: the recipe labels of the others do
    // not enter it, and their Positional ones are not carried at all
    const QymShape* base = spec.operands.front().body;
    uint32_t next_face = qym_next_positional(base->faces);
    uint32_t next_edge = qym_next_positional(base->edges);
    QymTaken faces;
    QymTaken edges;
    faces.absorbed = &q->absorbed;
    edges.absorbed = &q->absorbed;
    for (const QymOperand& o : spec.operands) {
        QymCarryInto into_faces{q->faces, next_face, o.carry, &q->split_of, &q->split_index, &spec.generated, faces};
        qym_carry_labels(history, o.body->shape, TopAbs_FACE, o.body->faces, into_faces);
        QymCarryInto into_edges{q->edges, next_edge, o.carry, nullptr, nullptr, nullptr, edges};
        qym_carry_labels(history, o.body->shape, TopAbs_EDGE, o.body->edges, into_edges);
        qym_carry_beside(history, *o.body, res, q->beside);
    }
    QymCounters next{next_face, next_edge};
    if (spec.recipe) spec.recipe(*q, next);
    qym_after_the_recipe(*q, next);
    qym_fill_unlabelled(q->shape, TopAbs_FACE, q->faces, next.faces);
    qym_fill_unlabelled(q->shape, TopAbs_EDGE, q->edges, next.edges);
    // the labels of what stands in the result and nothing else: a search by label finds no element that is gone
    qym_keep_standing(q->shape, TopAbs_FACE, q->faces);
    qym_keep_standing(q->shape, TopAbs_EDGE, q->edges);
    qym_keep_standing(q->shape, TopAbs_FACE, q->split_of);
    qym_keep_standing(q->shape, TopAbs_FACE, q->split_index);
    // THE FACES THE OPERATION MADE OR TRIMMED: every face that is not one of its operands' as it was. A face trimmed on
    // a plane keeps its surface and not its bounds - a boundary that ran off is where a botched body stands past its
    // source - so it counts with the faces made.
    TopTools_MapOfShape old;
    for (const QymOperand& o : spec.operands)
        for (TopExp_Explorer ex(o.body->shape, TopAbs_FACE); ex.More(); ex.Next()) old.Add(ex.Current());
    TopTools_MapOfShape fresh;
    for (TopExp_Explorer ex(q->shape, TopAbs_FACE); ex.More(); ex.Next())
        if (!old.Contains(ex.Current())) fresh.Add(ex.Current());
    q->fresh = fresh;
    if (spec.unify == QymUnify::Merge) {
        qym_unify(*q);
        qym_forget_memos(*q);
    }
    return q;
}

std::unique_ptr<QymShape> qym_born(const TopoDS_Shape& s, const QymRecipe& recipe) {
    if (s.IsNull()) return nullptr;
    auto q = std::make_unique<QymShape>();
    q->shape = s;
    QymCounters next{1, 1};
    if (recipe) recipe(*q, next);
    qym_after_the_recipe(*q, next);
    qym_fill_unlabelled(q->shape, TopAbs_FACE, q->faces, next.faces);
    qym_fill_unlabelled(q->shape, TopAbs_EDGE, q->edges, next.edges);
    return q;
}

// A copied or offset face has edges with one face only, and an edge is named after the pair of its faces: the face that
// stood across its source edge in the body is the second of the pair.
void qym_note_beside(const QymShape& body, const TopoDS_Shape& taken, QymHistory& made, QymLabels& beside) {
    TopTools_IndexedDataMapOfShapeListOfShape e2f;
    TopExp::MapShapesAndAncestors(body.shape, TopAbs_EDGE, TopAbs_FACE, e2f);
    TopTools_MapOfShape own;
    for (TopExp_Explorer f(taken, TopAbs_FACE); f.More(); f.Next()) own.Add(f.Current());
    TopTools_MapOfShape seen;
    for (TopExp_Explorer ex(taken, TopAbs_EDGE); ex.More(); ex.Next()) {
        if (!seen.Add(ex.Current())) continue;
        const int i = e2f.FindIndex(ex.Current());
        if (i < 1) continue;
        const QymLabel* across = nullptr;
        for (TopTools_ListIteratorOfListOfShape it(e2f.FindFromIndex(i)); it.More() && across == nullptr; it.Next())
            if (!own.Contains(it.Value())) across = body.faces.Seek(it.Value());
        if (across == nullptr) continue;
        for (TopTools_ListIteratorOfListOfShape it(made.Modified(ex.Current())); it.More(); it.Next())
            if (it.Value().ShapeType() == TopAbs_EDGE) beside.Bind(it.Value(), *across);
    }
}

// --- the entries of the naming ---------------------------------------------------------------------------------------

/// WHAT THE NAMING ASKS OF A SHAPE, gathered in one walk over it. Asked one by one, the naming of an operation walked
/// the body six times and drew a polyline of every edge (measured on the 18 blends of the case example: 752 ms of
/// naming, of it 242 ms the faces at the ends of edges and 183 ms the polylines).
struct QymNamingFacts {
    std::vector<QymFacePlaceRow> face_places;
    std::vector<QymSameSurfaceRow> same_surfaces;
    std::vector<QymEdgeFacesRow> edge_faces;
    std::vector<QymEndFaceRow> end_faces;
    std::vector<QymEdgeMiddleRow> edge_middles;
    std::vector<QymEdgeOnFaceRow> edges_on_face;
    std::vector<QymFaceSplitRow> face_splits;
    std::vector<QymAbsorbedRow> absorbed;
};

namespace {

/// The scale `along` and `across` of an edge on its face are written in: millionths of the face's range of parameters.
constexpr double QYM_PARAMETER_SCALE = 1.0e6;
/// A cosine this near zero between the normal of the face beside and the way to a piece leaves its side untold.
constexpr double QYM_SIDE_UNTOLD = 1e-9;

/// WHERE EACH LABELLED FACE LIES: its middle (`qym_face_middle`), the one point a name of a face is made from.
void qym_face_places(const QymShape& s, std::vector<QymFacePlaceRow>& out) {
    TopTools_MapOfShape seen;
    for (TopExp_Explorer ex(s.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        const QymLabel* label = s.faces.Seek(ex.Current());
        if (!seen.Add(ex.Current()) || label == nullptr) continue;
        const QymFaceMiddle middle = qym_face_middle(TopoDS::Face(ex.Current()));
        out.push_back(QymFacePlaceRow{*label, qym_point_of(middle.point), qym_vec_of(middle.normal)});
    }
}

/// THE FACES ON ONE SURFACE OF THE KERNEL: every face that shares its surface (the same object, at the same place)
/// with another face of the body, with the first face on that surface. The pieces of a split face keep the surface of
/// the face they were cut from, and the history of an operation does not always tell each of them (measured on the
/// filter: a window through a tube widened, the lower half of a wall came with no history). Faces that only lie in one
/// plane hold surfaces of their own and are not told.
void qym_same_surfaces(const QymShape& s, std::vector<QymSameSurfaceRow>& out) {
    struct Held {
        Handle(Geom_Surface) surface;
        TopLoc_Location at;
        QymLabel first;
        size_t count;
    };
    struct OnSurface {
        QymLabel face;
        size_t surface;
    };
    std::vector<Held> surfaces;
    std::vector<OnSurface> faces;
    TopTools_MapOfShape seen;
    for (TopExp_Explorer ex(s.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        const QymLabel* label = s.faces.Seek(ex.Current());
        if (!seen.Add(ex.Current()) || label == nullptr) continue;
        TopLoc_Location at;
        const Handle(Geom_Surface) su = BRep_Tool::Surface(TopoDS::Face(ex.Current()), at);
        if (su.IsNull()) continue;
        size_t k = 0;
        while (k < surfaces.size() && !(surfaces[k].surface == su && surfaces[k].at.IsEqual(at))) ++k;
        if (k == surfaces.size()) surfaces.push_back(Held{su, at, *label, 0});
        ++surfaces[k].count;
        faces.push_back(OnSurface{*label, k});
    }
    for (const OnSurface& f : faces)
        if (surfaces[f.surface].count >= 2) out.push_back(QymSameSurfaceRow{f.face, surfaces[f.surface].first});
}

/// AN EDGE'S NAME IS MADE OF THE PAIR OF ITS FACES. The kernel only reports the pairs, for edges with exactly two
/// faces, a free edge of a sheet with the face that stood beside it, and an edge inside one face with that face twice.
void qym_edge_faces(const QymShape& s, const TopTools_IndexedDataMapOfShapeListOfShape& e2f,
                    std::vector<QymEdgeFacesRow>& out) {
    for (int i = 1; i <= e2f.Extent(); ++i) {
        const TopoDS_Shape& e = e2f.FindKey(i);
        const TopTools_ListOfShape& fs = e2f.FindFromIndex(i);
        const QymLabel* edge = s.edges.Seek(e);
        if (edge == nullptr || fs.IsEmpty()) continue;
        // a free edge of a sheet pairs its one face with the face that stood beside it in the body it came from
        const QymLabel* beside = fs.Extent() == 1 ? s.beside.Seek(e) : nullptr;
        // AN EDGE LYING INSIDE ONE FACE - internal to it, the face on both of its sides - pairs the face with itself,
        // as a seam does. An auger flight welded flush with the end of its shaft leaves one in the end face (0.5 mm,
        // from r = 4.5 to 5): it has one face above it, no pair, and it stayed Positional while every other edge had a
        // name.
        bool inside_one = false;
        if (fs.Extent() == 1 && beside == nullptr) {
            for (TopExp_Explorer ex(fs.First(), TopAbs_EDGE); ex.More() && !inside_one; ex.Next())
                inside_one = ex.Current().IsSame(e) && (ex.Current().Orientation() == TopAbs_INTERNAL ||
                                                        ex.Current().Orientation() == TopAbs_EXTERNAL);
        }
        if (fs.Extent() != 2 && beside == nullptr && !inside_one) continue;
        const QymLabel* first = s.faces.Seek(fs.First());
        if (first == nullptr) continue;
        const QymLabel* second = beside != nullptr ? beside : inside_one ? first : s.faces.Seek(fs.Last());
        if (second == nullptr) continue;
        out.push_back(QymEdgeFacesRow{*edge, *first, *second});
    }
}

/// WHAT TELLS TWO EDGES OF ONE FACE PAIR APART IS NOT A NUMBER BUT THEIR ENDS. A through slot gives an upper and a
/// lower edge between the same walls; ranked by the kernel's number, the twins swapped places silently on any edit
/// higher up (on a real part 12 edges of 36, and a fillet landed in the wrong spot). The stable mark is which faces
/// meet at the edge's ends apart from its own two: the cap for the upper edge, the floor for the lower one.
void qym_end_faces(const QymShape& s, const TopTools_IndexedDataMapOfShapeListOfShape& e2f,
                   const TopTools_IndexedDataMapOfShapeListOfShape& v2f, std::vector<QymEndFaceRow>& out) {
    for (int i = 1; i <= e2f.Extent(); ++i) {
        const TopoDS_Shape& e = e2f.FindKey(i);
        const QymLabel* edge = s.edges.Seek(e);
        if (edge == nullptr) continue;
        std::set<QymLabel, QymLabelLess> mine;
        for (TopTools_ListIteratorOfListOfShape it(e2f.FindFromIndex(i)); it.More(); it.Next())
            if (const QymLabel* f = s.faces.Seek(it.Value())) mine.insert(*f);
        std::set<QymLabel, QymLabelLess> around;
        for (TopExp_Explorer vx(e, TopAbs_VERTEX); vx.More(); vx.Next()) {
            const int vi = v2f.FindIndex(vx.Current());
            if (vi < 1) continue;
            for (TopTools_ListIteratorOfListOfShape it(v2f.FindFromIndex(vi)); it.More(); it.Next())
                if (const QymLabel* f = s.faces.Seek(it.Value()))
                    if (mine.count(*f) == 0) around.insert(*f);
        }
        for (const QymLabel& f : around) out.push_back(QymEndFaceRow{*edge, f});
    }
}

/// WHERE EACH EDGE STANDS: the point of its curve at the middle of its range; a degenerate edge stands at its vertex. A
/// point of the curve, not a polyline: what the naming asks is a place to order edges it cannot tell apart, and a
/// polyline of every edge took 183 ms of 752 ms of the naming of the 18 blends of the case example.
void qym_edge_middles(const QymShape& s, std::vector<QymEdgeMiddleRow>& out) {
    TopTools_MapOfShape seen;
    for (TopExp_Explorer ex(s.shape, TopAbs_EDGE); ex.More(); ex.Next()) {
        const QymLabel* label = s.edges.Seek(ex.Current());
        if (!seen.Add(ex.Current()) || label == nullptr) continue;
        const TopoDS_Edge& e = TopoDS::Edge(ex.Current());
        gp_Pnt at;
        Standard_Real f = 0.0, l = 0.0;
        TopLoc_Location loc;
        const Handle(Geom_Curve) c = BRep_Tool::Degenerated(e) ? Handle(Geom_Curve)() : BRep_Tool::Curve(e, loc, f, l);
        if (!c.IsNull()) {
            at = c->Value(0.5 * (f + l)).Transformed(loc.Transformation());
        } else {
            TopExp_Explorer vx(e, TopAbs_VERTEX);
            if (vx.More()) at = BRep_Tool::Pnt(TopoDS::Vertex(vx.Current()));
        }
        out.push_back(QymEdgeMiddleRow{*label, qym_point_of(at)});
    }
}

/// `v` as a place in [lo, hi], in millionths.
uint32_t qym_part_of(double v, double lo, double hi) noexcept {
    const double t = hi > lo ? (v - lo) / (hi - lo) : 0.0;
    return static_cast<uint32_t>(std::llround(std::min(1.0, std::max(0.0, t)) * QYM_PARAMETER_SCALE));
}

/// THE EDGES THAT HAVE ONE FACE ON BOTH SIDES - the seam where a round face closes, an edge lying inside a face - and
/// where each stands on its face: for a seam, along it and then across; for an edge inside, along U and then V. The
/// name of such an edge is told by this, never by the order the edges come in.
void qym_edges_on_face(const QymShape& s, const TopTools_IndexedDataMapOfShapeListOfShape& e2f,
                       std::vector<QymEdgeOnFaceRow>& out) {
    for (int i = 1; i <= e2f.Extent(); ++i) {
        const TopoDS_Edge edge = TopoDS::Edge(e2f.FindKey(i));
        const TopTools_ListOfShape& fs = e2f.FindFromIndex(i);
        const QymLabel* label = s.edges.Seek(edge);
        if (label == nullptr || fs.IsEmpty() || BRep_Tool::Degenerated(edge)) continue;
        const TopoDS_Face face = TopoDS::Face(fs.First());
        bool one_face = true;
        for (TopTools_ListIteratorOfListOfShape it(fs); it.More(); it.Next())
            one_face = one_face && it.Value().IsSame(face);
        if (!one_face) continue;
        Standard_Real u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
        BRepTools::UVBounds(face, u0, u1, v0, v1);
        Standard_Real a = 0.0, b = 0.0;
        const Handle(Geom2d_Curve) on = BRep_Tool::CurveOnSurface(edge, face, a, b);
        if (on.IsNull()) continue;
        const gp_Pnt2d mid = on->Value(0.5 * (a + b));
        QymEdgeOnFaceRow row{*label, QymOnFace::Inside, qym_part_of(mid.X(), u0, u1), qym_part_of(mid.Y(), v0, v1)};
        if (BRep_Tool::IsClosed(edge, face)) {
            Standard_Real c = 0.0, d = 0.0;
            const Handle(Geom2d_Curve) other = BRep_Tool::CurveOnSurface(TopoDS::Edge(edge.Reversed()), face, c, d);
            const gp_Pnt2d there = other.IsNull() ? mid : other->Value(0.5 * (c + d));
            const bool closes_along_u = std::abs(there.X() - mid.X()) >= std::abs(there.Y() - mid.Y());
            // a revolution closes along U at the plane of its profile, a cylinder at the start of its curve; along the
            // seam first: a seam closing along U runs along V
            row.kind = closes_along_u ? QymOnFace::SeamAlongU : QymOnFace::SeamAlongV;
            row.along = closes_along_u ? qym_part_of(mid.Y(), v0, v1) : qym_part_of(mid.X(), u0, u1);
            row.across = closes_along_u ? qym_part_of(std::min(mid.X(), there.X()), u0, u1)
                                        : qym_part_of(std::min(mid.Y(), there.Y()), v0, v1);
        }
        out.push_back(row);
    }
}

/// The pieces of faces the operation split, each with the label of the face it was cut from and its place.
void qym_face_splits(const QymShape& s, std::vector<QymFaceSplitRow>& out) {
    TopTools_MapOfShape seen;
    for (TopExp_Explorer ex(s.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        const QymLabel* of = s.split_of.Seek(ex.Current());
        const QymLabel* label = s.faces.Seek(ex.Current());
        if (!seen.Add(ex.Current()) || of == nullptr || label == nullptr) continue;
        const uint32_t* index = s.split_index.Seek(ex.Current());
        out.push_back(QymFaceSplitRow{*label, *of, index != nullptr ? *index : 1U});
    }
}

/// A piece of a split face and a face beside it.
struct QymPieceBeside {
    QymLabel piece;
    QymLabel beside;
};

struct QymPieceBesideLess {
    bool operator()(const QymPieceBeside& a, const QymPieceBeside& b) const noexcept {
        const QymLabelLess less;
        if (less(a.piece, b.piece)) return true;
        if (less(b.piece, a.piece)) return false;
        return less(a.beside, b.beside);
    }
};

/// The side of the face `beside` the piece lies on, at the middle of the edge `edge` between the two: the normal of the
/// face beside there (its orientation in the body counted) against the line from there to the centre of the piece.
QymSide qym_side_of(const TopoDS_Edge& edge, const TopoDS_Face& beside, const gp_Pnt& centre) {
    Standard_Real u0 = 0.0, u1 = 0.0;
    const Handle(Geom2d_Curve) uv = BRep_Tool::CurveOnSurface(edge, beside, u0, u1);
    if (uv.IsNull()) return QymSide::On;
    const gp_Pnt2d at = uv->Value(0.5 * (u0 + u1));
    BRepGProp_Face face(beside);
    gp_Pnt on;
    gp_Vec normal;
    face.Normal(at.X(), at.Y(), on, normal);
    const gp_Vec to(on, centre);
    if (!(normal.Magnitude() > 0.0) || !(to.Magnitude() > 0.0)) return QymSide::On;
    const double along = normal.Normalized().Dot(to.Normalized());
    return along > QYM_SIDE_UNTOLD ? QymSide::Front : along < -QYM_SIDE_UNTOLD ? QymSide::Back : QymSide::On;
}

}  // namespace

extern "C" {

QymStatus qym_naming_facts(const QymContext* cx, const QymShape* shape, QymNamingFacts** out) noexcept {
    return qym_guarded("naming/facts", [&]() -> QymStatus {
        const QymStatus need = qym_need("naming/facts", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "naming/facts");
        auto facts = std::make_unique<QymNamingFacts>();
        TopTools_IndexedDataMapOfShapeListOfShape e2f;
        TopTools_IndexedDataMapOfShapeListOfShape v2f;
        TopExp::MapShapesAndAncestors(shape->shape, TopAbs_EDGE, TopAbs_FACE, e2f);
        TopExp::MapShapesAndAncestors(shape->shape, TopAbs_VERTEX, TopAbs_FACE, v2f);
        qym_face_places(*shape, facts->face_places);
        qym_same_surfaces(*shape, facts->same_surfaces);
        qym_edge_faces(*shape, e2f, facts->edge_faces);
        qym_end_faces(*shape, e2f, v2f, facts->end_faces);
        qym_edge_middles(*shape, facts->edge_middles);
        qym_edges_on_face(*shape, e2f, facts->edges_on_face);
        qym_face_splits(*shape, facts->face_splits);
        facts->absorbed = shape->absorbed;
        return qym_hand_out(std::move(facts), out, "naming/facts");
    });
}

QymStatus qym_naming_facts_view(const QymNamingFacts* facts, QymNamingFactsView* view) noexcept {
    return qym_guarded("naming/facts/view", [&]() -> QymStatus {
        const QymStatus need = qym_need("naming/facts/view", {{"null facts", facts}, {"null view", view}});
        if (!qym_is_ok(need)) return need;
        *view = QymNamingFactsView{qym_slice_of(facts->face_places),  qym_slice_of(facts->same_surfaces),
                                   qym_slice_of(facts->edge_faces),   qym_slice_of(facts->end_faces),
                                   qym_slice_of(facts->edge_middles), qym_slice_of(facts->edges_on_face),
                                   qym_slice_of(facts->face_splits),  qym_slice_of(facts->absorbed)};
        return qym_ok();
    });
}

QymStatus qym_naming_facts_free(QymNamingFacts* facts) noexcept {
    return qym_guarded("naming/facts/free", [&]() -> QymStatus {
        const QymStatus need = qym_need("naming/facts/free", {{"null facts", facts}});
        if (!qym_is_ok(need)) return need;
        delete facts;
        return qym_ok();
    });
}

// WHICH SIDE OF EACH FACE BESIDE IT A PIECE OF A SPLIT FACE LIES ON. A piece is told by this, not by how many pieces
// there are: the count changes with the cut, the side does not.
QymStatus qym_naming_piece_sides(const QymContext* cx, const QymPieceSidesAsk* ask, QymRows** rows) noexcept {
    return qym_guarded("naming/piece-sides", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("naming/piece-sides", {{"null context", cx}, {"null request", ask}, {"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        *rows = nullptr;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Asked, "naming/piece-sides");
        if (!qym_slice_ok(ask->pieces)) return qym_fault("naming/piece-sides", "null list of pieces");
        const QymShape& s = *ask->shape;
        std::set<QymLabel, QymLabelLess> wanted;
        for (const QymLabel& p : qym_items(ask->pieces)) wanted.insert(p);
        TopTools_IndexedDataMapOfShapeListOfShape e2f;
        TopExp::MapShapesAndAncestors(s.shape, TopAbs_EDGE, TopAbs_FACE, e2f);
        std::map<const TopoDS_TShape*, gp_Pnt> centres;
        const auto centre = [&](const TopoDS_Face& f) {
            const auto it = centres.find(f.TShape().get());
            if (it != centres.end()) return it->second;
            GProp_GProps g;
            BRepGProp::SurfaceProperties(f, g);
            return centres.emplace(f.TShape().get(), g.CentreOfMass()).first->second;
        };
        std::set<QymPieceBeside, QymPieceBesideLess> told;
        std::vector<QymPieceSideRow> out;
        for (int i = 1; i <= e2f.Extent() && !wanted.empty(); ++i) {
            const TopTools_ListOfShape& fs = e2f.FindFromIndex(i);
            if (fs.Extent() != 2 || fs.First().IsSame(fs.Last())) continue;
            const TopoDS_Edge edge = TopoDS::Edge(e2f.FindKey(i));
            if (BRep_Tool::Degenerated(edge)) continue;
            for (int k = 0; k < 2; ++k) {
                const TopoDS_Face piece = TopoDS::Face(k == 0 ? fs.First() : fs.Last());
                const TopoDS_Face beside = TopoDS::Face(k == 0 ? fs.Last() : fs.First());
                const QymLabel* p = s.faces.Seek(piece);
                const QymLabel* b = s.faces.Seek(beside);
                if (p == nullptr || b == nullptr || wanted.count(*p) == 0) continue;
                if (!told.insert(QymPieceBeside{*p, *b}).second) continue;
                out.push_back(QymPieceSideRow{*p, *b, qym_side_of(edge, beside, centre(piece))});
            }
        }
        return qym_hand_out(qym_rows_of(std::move(out)), rows, "naming/piece-sides");
    });
}

// A SPLIT AND ABSORBED RECORD IS TOLD ONCE: the naming reads the records after the operation, names the pieces and
// relabels the faces. A record that survives that is folded by THE NEXT operation into its own group, which re-elects
// the keeper of the name - the name moves onto a neighbour, and a reference written earlier leads to another face
// (measured in a live scenario: the body came out with 26 faces instead of 56, and pushing a face stopped building).
QymStatus qym_naming_relabel(const QymContext* cx, const QymRelabelAsk* ask, QymRelabelOut* out) noexcept {
    return qym_guarded("naming/relabel", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("naming/relabel", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->shape)) return qym_not_held(QymInput::Source, "naming/relabel");
        if (!qym_slice_ok(ask->faces) || !qym_slice_ok(ask->edges))
            return qym_fault("naming/relabel", "null list of labels");
        QymShape& s = *ask->shape;
        const auto relabel = [&](TopAbs_ShapeEnum type, const QymSlice<QymRelabel>& pairs, QymLabels& labels) {
            std::map<QymLabel, QymLabel, QymLabelLess> to;
            for (const QymRelabel& r : qym_items(pairs)) to[r.from] = r.to;
            QymLabels now;
            uint32_t changed = 0;
            for (TopExp_Explorer ex(s.shape, type); ex.More(); ex.Next()) {
                const QymLabel* was = labels.Seek(ex.Current());
                if (was == nullptr || now.IsBound(ex.Current())) continue;
                const auto found = to.find(*was);
                now.Bind(ex.Current(), found == to.end() ? *was : found->second);
                if (found != to.end()) ++changed;
            }
            labels = now;
            return changed;
        };
        const uint32_t faces = relabel(TopAbs_FACE, ask->faces, s.faces);
        const uint32_t edges = relabel(TopAbs_EDGE, ask->edges, s.edges);
        s.split_of.Clear();
        s.split_index.Clear();
        s.absorbed.clear();
        *out = QymRelabelOut{faces, edges};
        return qym_ok();
    });
}

// ONE LABEL, ONE EDGE: a label the history gave to several edges of the body - the two pieces of an edge cut by a split
// of the faces beside it, each taking the label of the whole - is taken from every one of them, and each gets a
// Positional number of its own; the naming then names each by the pair of faces it runs between, the piece between the
// faces of the old pair taking the old name back. Relabelled by label, two edges wearing one could not be told apart: a
// rounding picked on the upper piece of an edge took the lower after any rebuild.
QymStatus qym_naming_unshare_edges(const QymContext* cx, QymShape* shape, QymUnshareOut* out) noexcept {
    return qym_guarded("naming/unshare-edges", [&]() -> QymStatus {
        const QymStatus need = qym_need("naming/unshare-edges", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Source, "naming/unshare-edges");
        TopTools_IndexedMapOfShape edges;
        TopExp::MapShapes(shape->shape, TopAbs_EDGE, edges);
        std::map<QymLabel, uint32_t, QymLabelLess> wearing;
        for (int i = 1; i <= edges.Extent(); ++i)
            if (const QymLabel* label = shape->edges.Seek(edges(i))) ++wearing[*label];
        uint32_t next = qym_next_positional(shape->edges);
        uint32_t given = 0;
        for (int i = 1; i <= edges.Extent(); ++i) {
            const QymLabel* label = shape->edges.Seek(edges(i));
            if (label == nullptr || wearing[*label] < 2) continue;
            shape->edges.ChangeFind(edges(i)) = qym_positional(next++);
            ++given;
        }
        *out = QymUnshareOut{given};
        return qym_ok();
    });
}

}  // extern "C"
