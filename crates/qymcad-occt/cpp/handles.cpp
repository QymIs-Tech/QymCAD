// THE LIFE OF WHAT THE BRIDGE HANDS OUT: shapes freed and copied, row lists viewed and freed, and the shape of its own
// an algorithm that may write into its arguments works on (`qym_own_copy`).

#include "common.hpp"

#include <BRepBuilderAPI_Copy.hxx>
#include <TopExp.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedMap.hxx>
#include <NCollection_List.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

namespace {

/// Every record of `from` about the elements of type `type` of `s`, carried to what the copy made of each.
template <class Value>
void qym_carry_to_copy(const TopoDS_Shape& s, TopAbs_ShapeEnum type, BRepBuilderAPI_Copy& copier,
                       const QymShapeMap<Value>& from,
                       QymShapeMap<Value>& to) {
    if (from.IsEmpty()) return;
    QymShapeIndex own;
    TopExp::MapShapes(s, type, own);
    for (int i = 1; i <= own.Extent(); ++i) {
        const Value* value = from.Seek(own(i));
        if (value == nullptr) continue;
        for (QymShapeList::Iterator c(copier.Modified(own(i))); c.More(); c.Next())
            to.Bind(c.Value(), *value);
    }
}

/// The copy of `s` with every label and record carried to its elements.
QymShape qym_copied(const QymContext& cx, const QymShape& s, QymTrianglesHeld held) {
    if (cx.tally != nullptr) cx.tally->copies.fetch_add(1, std::memory_order_relaxed);
    BRepBuilderAPI_Copy copier(s.shape, true, held == QymTrianglesHeld::Carried);
    QymShape out;
    out.shape = copier.Shape();
    out.absorbed = s.absorbed;
    qym_carry_to_copy(s.shape, TopAbs_FACE, copier, s.faces, out.faces);
    qym_carry_to_copy(s.shape, TopAbs_EDGE, copier, s.edges, out.edges);
    qym_carry_to_copy(s.shape, TopAbs_FACE, copier, s.split_of, out.split_of);
    qym_carry_to_copy(s.shape, TopAbs_FACE, copier, s.split_index, out.split_index);
    qym_carry_to_copy(s.shape, TopAbs_EDGE, copier, s.beside, out.beside);
    return out;
}

}  // namespace

// A body of the cache shares its edges and vertices with the bodies before it and beside it, and an algorithm of OCCT
// may raise the tolerances of what it is given (measured on the case of the examples: a chamfer of 3, the sum of the
// tolerances of its body 0.0720624 -> 0.0744600), so written in place it writes into bodies other threads read. The
// labels are asked of what the body holds: the copy answers only of its own. A copy of the topology alone (`copyGeom`
// false) is no way out: a boolean on it lost an edge along a seam from its result. What is remembered of the body (its
// volumes, its validity, its box, the faces it made) is not carried: it is asked of the copy as it stands.
QymShape qym_own_copy(const QymContext& cx, const QymShape& s) {
    return qym_copied(cx, s, QymTrianglesHeld::Dropped);
}



extern "C" {

QymStatus qym_shape_free(QymShape* shape) noexcept {
    return qym_guarded("shape/free", [&]() -> QymStatus {
        const QymStatus need = qym_need("shape/free", {{"null shape", shape}});
        if (!qym_is_ok(need)) return need;
        // a pointer that holds no live shape is not deleted: deleting it would free what the bridge never made
        if (!qym_alive(shape)) return qym_fault("shape/free", "the pointer holds no live shape of the bridge");
        delete shape;
        return qym_ok();
    });
}

QymStatus qym_shape_copy(const QymContext* cx, const QymShape* shape, QymTrianglesHeld held, QymShape** out) noexcept {
    return qym_guarded("shape/copy", [&]() -> QymStatus {
        const QymStatus need = qym_need("shape/copy", {{"null context", cx}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "shape/copy");
        auto made = std::make_unique<QymShape>(qym_copied(*cx, *shape, held));
        if (made->shape.IsNull()) return qym_fault("shape/copy", "the copy of the shape is empty");
        // WHAT IS REMEMBERED OF THE BODY GOES WITH THE COPY HANDED OUT: the copy is the same geometry, and an operation
        // never writes into a handed shape (it works on a copy of its own, `qym_own_copy`; the two heals that change a
        // shape in place forget what is remembered). A blend answered from the memory of blends is such a copy: asked
        // again of it, the check of a sound solid took 486 ms and the rough volume 66 ms of a fillet applied on the
        // case of the examples (534 faces). The faces the operation made are shapes of the original and stay behind.
        made->exact_volume = shape->exact_volume;
        made->rough_volume = shape->rough_volume;
        made->validity = shape->validity;
        made->exact_box = shape->exact_box;
        made->contours_laid_on_surface = shape->contours_laid_on_surface;
        return qym_hand_out(std::move(made), out, "shape/copy");
    });
}

QymStatus qym_shape_again(const QymShape* shape, QymShape** out) noexcept {
    return qym_guarded("shape/again", [&]() -> QymStatus {
        const QymStatus need = qym_need("shape/again", {{"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Source, "shape/again");
        return qym_hand_out(std::make_unique<QymShape>(*shape), out, "shape/again");
    });
}

QymStatus qym_rows_view(const QymRows* rows, QymRowsView* view) noexcept {
    return qym_guarded("rows/view", [&]() -> QymStatus {
        const QymStatus need = qym_need("rows/view", {{"null rows", rows}, {"null view", view}});
        if (!qym_is_ok(need)) return need;
        *view = QymRowsView{rows->kind, rows->row_size, rows->count, rows->count == 0 ? nullptr : rows->data};
        return qym_ok();
    });
}

QymStatus qym_rows_free(QymRows* rows) noexcept {
    return qym_guarded("rows/free", [&]() -> QymStatus {
        const QymStatus need = qym_need("rows/free", {{"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        delete rows;
        return qym_ok();
    });
}

}  // extern "C"
