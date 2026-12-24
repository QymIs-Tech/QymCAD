#pragma once
// WHAT EVERY C++ FILE OF THE BRIDGE IS WRITTEN WITH: the status of an entry and its guard, the checks of what an entry
// is handed, the shape a handle points to and the labels it carries, the row lists, the conversions from the records
// to OCCT's types, the booleans with the session's parallel switch, the locks on what OCCT shares across the process,
// and the one door a result is named through; the histories the carrying of labels reads are in `histories.hpp`. A
// helper used by one file stays `static` in it; what stands here is shared, and each declaration says which file
// defines it.

#include <Adaptor3d_Surface.hxx>
#include <ChFi3d_WorkDone.hxx>
#include <Message_ProgressScope.hxx>
#include <BOPAlgo_Alerts.hxx>
#include <Message_ProgressIndicator.hxx>
#include <Bnd_Box.hxx>
#include <BRep_Tool.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <ElSLib.hxx>
#include <BRepBuilderAPI_MakeShape.hxx>
#include <BRepBuilderAPI_Sewing.hxx>
#include <BRepTools.hxx>
#include <BRepTools_History.hxx>
#include <BRepTools_Modifier.hxx>
#include <BRepTools_ReShape.hxx>
#include <NCollection_DataMap.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <Standard_ErrorHandler.hxx>
#include <Standard_Failure.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS_Shape.hxx>
#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shape.hxx>
#include <TopoDS_Wire.hxx>
#include <gp.hxx>
#include <gp_Ax1.hxx>
#include <gp_Ax3.hxx>
#include <gp_Cylinder.hxx>
#include <gp_Dir.hxx>
#include <gp_Pln.hxx>
#include <gp_Pnt.hxx>
#include <gp_Pnt2d.hxx>
#include <gp_Trsf.hxx>
#include <gp_Vec.hxx>
#include <gp_XYZ.hxx>

#include <algorithm>
#include <cmath>
#include <cstring>
#include <exception>
#include <functional>
#include <initializer_list>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "ffi.hpp"
#include "histories.hpp"
#include "collections.hpp"

// --- the status ------------------------------------------------------------------------------------------------------

/// Write `"where: what"` into `detail`, cut at the last whole UTF-8 character that fits. Allocates nothing and cannot
/// throw, so a `catch` may call it. A null `what` writes `where` alone.
inline void qym_write_detail(QymDetail& detail, const char* where, const char* what) noexcept {
    size_t len = 0;
    const auto put = [&](const char* text) noexcept {
        if (text == nullptr) return;
        const size_t want = std::strlen(text);
        size_t take = want < QYM_DETAIL_TEXT - len ? want : QYM_DETAIL_TEXT - len;
        // never end inside a character: back off while the first byte left out continues the one before it
        while (take > 0 && take < want && (static_cast<unsigned char>(text[take]) & 0xC0U) == 0x80U) --take;
        std::memcpy(detail.text + len, text, take);
        len += take;
    };
    put(where);
    if (what != nullptr && what[0] != '\0') {
        put(": ");
        put(what);
    }
    detail.len = static_cast<uint32_t>(len);
}

/// The status of an entry that did its work.
inline QymStatus qym_ok() noexcept {
    QymStatus status{};
    status.reason = QymReason::Ok;
    return status;
}

/// Whether a status says the work was done.
inline bool qym_is_ok(const QymStatus& status) noexcept { return status.reason == QymReason::Ok; }

/// Facts with every byte zero: the start of every payload, its fields then assigned one by one, so every byte of the
/// union the Rust side may read is initialised.
inline QymReasonFacts qym_facts() noexcept {
    QymReasonFacts facts;
    std::memset(&facts, 0, sizeof facts);
    return facts;
}

/// A refusal with facts: `where` the step (`"fillet/build"`), `what` the kernel's own words or the rule that refused.
inline QymStatus qym_refuse_with(QymReason reason, const QymReasonFacts& facts, const char* where,
                                 const char* what) noexcept {
    QymStatus status{};
    status.reason = reason;
    std::memcpy(&status.facts, &facts, sizeof facts);
    qym_write_detail(status.detail, where, what);
    return status;
}

/// A refusal whose reason carries no payload.
inline QymStatus qym_refuse(QymReason reason, const char* where, const char* what) noexcept {
    return qym_refuse_with(reason, qym_facts(), where, what);
}

/// A fault inside the kernel: an exception, a success with nothing returned, a broken contract of a caller.
inline QymStatus qym_fault(const char* where, const char* what) noexcept {
    return qym_refuse(QymReason::KernelFault, where, what);
}

/// A shape of the request that is not there.
inline QymStatus qym_not_held(QymInput input, const char* where) noexcept {
    QymReasonFacts facts = qym_facts();
    facts.body_not_held.input = input;
    return qym_refuse_with(QymReason::BodyNotHeld, facts, where, "a shape of the request is null");
}

/// A size of the request at zero or below.
inline QymStatus qym_not_above_zero(QymSizeName size, const char* where) noexcept {
    QymReasonFacts facts = qym_facts();
    facts.not_above_zero.size = size;
    return qym_refuse_with(QymReason::NotAboveZero, facts, where, "a size is zero or below");
}

/// A list of the request that names nothing.
inline QymStatus qym_nothing_named(QymNamed what, const char* where) noexcept {
    QymReasonFacts facts = qym_facts();
    facts.nothing_named.what = what;
    return qym_refuse_with(QymReason::NothingNamed, facts, where, "nothing was named");
}

/// None of the faces (`QymReason::FacesNotFound`) or edges (`QymReason::EdgesNotFound`) named is on the body.
inline QymStatus qym_names_lost(QymReason reason, QymLostFacts lost, const char* where) noexcept {
    QymReasonFacts facts = qym_facts();
    if (reason == QymReason::EdgesNotFound) {
        facts.edges_not_found.missing = lost.missing;
        facts.edges_not_found.held = lost.held;
    } else {
        facts.faces_not_found.missing = lost.missing;
        facts.faces_not_found.held = lost.held;
    }
    return qym_refuse_with(reason, facts, where, "the names asked are not on the body");
}

/// Set up the handlers that turn a fault inside OCCT into a `Standard_Failure` on this thread (`OSD` per thread).
/// Defined in `signals.cpp`.
void qym_signals_here() noexcept;

/// THE WORK OF A CALL STOPPED BY THE PERSON: thrown inside an algorithm the stop was asked of, caught by the guard of
/// the entry and said `Stopped` - nothing lands.
struct QymStopped : std::exception {
    const char* what() const noexcept override { return "stopped"; }
};

/// Whether the stop `hook` stands for was asked: a hook with no function never stops. The one reading of a hook.
inline bool qym_hook_asked(const QymStopHook& hook) noexcept {
    return hook.asked != nullptr && hook.asked(hook.data) != 0;
}

/// HOW AN ALGORITHM OF OCCT HEARS A STOP: its range of progress asks the hook of the call at every step OCCT takes
/// (`UserBreak`, from any thread of the pool), and shows nothing.
class QymProgress : public Message_ProgressIndicator {
public:
    explicit QymProgress(const QymStopHook& hook) : myHook(hook) {}
    bool UserBreak() override { return qym_hook_asked(myHook); }
    void Show(const Message_ProgressScope&, const bool) override {}

private:
    QymStopHook myHook;
};

/// WHETHER THE STOP OF THE CALL `cx` WAS ASKED, read between the steps of a work that has no range of progress of its
/// own (a loop of faces meshed one by one). A context with no hook never stops.
inline bool qym_stop_asked(const QymContext& cx) noexcept { return qym_hook_asked(cx.stop); }

/// The work of the call `cx` ends where its stop was asked: thrown, caught by the guard of the entry, said `Stopped`.
inline void qym_hear(const QymContext& cx) {
    if (qym_stop_asked(cx)) throw QymStopped();
}

/// How many triangles, corners or sides a loop over a mesh looks at between two hearings of the stop.
inline constexpr size_t QYM_LOOKED_AT_A_HEARING = 1024;

/// The stop of the call `cx` heard at the item `i` of a long loop: at the first of every `QYM_LOOKED_AT_A_HEARING`.
inline void qym_hear_at(const QymContext& cx, size_t i) {
    if (i % QYM_LOOKED_AT_A_HEARING == 0) qym_hear(cx);
}

/// THE GUARD OF EVERY ENTRY: `work` run with OCCT's signals turned into exceptions on this thread and a jump point set
/// (`OCC_CATCH_SIGNALS`), every exception caught and written as `KernelFault` with its words. `where` names the
/// entry's step (`"fillet"`).
template <class Work>
QymStatus qym_guarded(const char* where, Work&& work) noexcept {
    try {
        qym_signals_here();
        OCC_CATCH_SIGNALS
        return work();
    } catch (QymStopped const&) {
        return qym_refuse(QymReason::Stopped, where, "the person stopped the work");
    } catch (Standard_Failure const& failure) {
        return qym_fault(where, failure.what());
    } catch (std::exception const& failure) {
        return qym_fault(where, failure.what());
    } catch (...) {
        return qym_fault(where, "an exception of no known kind");
    }
}

/// A pointer an entry is handed and what it is called in a refusal.
struct QymNeeded {
    const char* what;
    const void* pointer;
};

/// The first null among the pointers an entry needs (the context, the request, the outputs), as a `KernelFault`
/// naming it; `Ok` when none is null. Shapes inside a request are checked with `qym_alive` instead, which refuses a
/// null one with `BodyNotHeld`.
inline QymStatus qym_need(const char* where, std::initializer_list<QymNeeded> needed) noexcept {
    for (const QymNeeded& one : needed)
        if (one.pointer == nullptr) return qym_fault(where, one.what);
    return qym_ok();
}

// --- lists -----------------------------------------------------------------------------------------------------------

/// Whether a list is sound: empty, or with items behind a pointer.
template <class T>
inline bool qym_slice_ok(const QymSlice<T>& slice) noexcept {
    return slice.len == 0 || slice.ptr != nullptr;
}

/// The items of a sound list, for a range `for`.
template <class T>
struct QymItems {
    const T* first;
    const T* last;
    const T* begin() const noexcept { return first; }
    const T* end() const noexcept { return last; }
};

template <class T>
inline QymItems<T> qym_items(const QymSlice<T>& slice) noexcept {
    if (slice.len == 0 || slice.ptr == nullptr) return QymItems<T>{nullptr, nullptr};
    return QymItems<T>{slice.ptr, slice.ptr + slice.len};
}

/// A list borrowing the items of `held`, valid while `held` is alive and unchanged.
template <class T>
inline QymSlice<T> qym_slice_of(const std::vector<T>& held) noexcept {
    return QymSlice<T>{held.empty() ? nullptr : held.data(), held.size()};
}

/// Text borrowing `held`, valid while `held` is alive and unchanged.
inline QymStr qym_str_of(const std::string& held) noexcept {
    return QymStr{held.empty() ? nullptr : held.data(), held.size()};
}

// --- conversions from the records ------------------------------------------------------------------------------------

inline gp_Pnt qym_pnt(const QymPoint3& p) noexcept { return gp_Pnt(p.x, p.y, p.z); }
inline gp_Vec qym_vec(const QymVec3& v) noexcept { return gp_Vec(v.x, v.y, v.z); }
inline QymPoint3 qym_point_of(const gp_Pnt& p) noexcept { return QymPoint3{p.X(), p.Y(), p.Z()}; }
inline QymVec3 qym_vec_of(const gp_Vec& v) noexcept { return QymVec3{v.X(), v.Y(), v.Z()}; }
inline QymVec3 qym_vec_of(const gp_Dir& d) noexcept { return QymVec3{d.X(), d.Y(), d.Z()}; }

/// A unit direction from `v`, or false when `v` is not longer than `gp::Resolution()` (a `gp_Dir` of it would throw).
inline bool qym_dir(const QymVec3& v, gp_Dir& out) noexcept {
    const double length = std::sqrt(v.x * v.x + v.y * v.y + v.z * v.z);
    if (!(length > gp::Resolution())) return false;
    out = gp_Dir(v.x / length, v.y / length, v.z / length);
    return true;
}

/// An axis from its record, or false when its direction has no length.
inline bool qym_ax1(const QymAxis& axis, gp_Ax1& out) noexcept {
    gp_Dir direction;
    if (!qym_dir(axis.direction, direction)) return false;
    out = gp_Ax1(qym_pnt(axis.origin), direction);
    return true;
}

/// A plane from its record, or false when its normal has no length.
inline bool qym_pln(const QymPlane& plane, gp_Pln& out) noexcept {
    gp_Dir normal;
    if (!qym_dir(plane.normal, normal)) return false;
    out = gp_Pln(qym_pnt(plane.origin), normal);
    return true;
}

/// A FACE OF `plane` spanning `half` each way about the foot of `about` on it: what a split cuts a body by and what a
/// prism up to a plane is trimmed by. Laid about the plane's own origin, a face of a datum offset far from the body
/// missed it.
inline TopoDS_Face qym_plane_face(const gp_Pln& plane, const gp_Pnt& about, double half) {
    double u = 0.0;
    double v = 0.0;
    ElSLib::Parameters(plane, about, u, v);
    return BRepBuilderAPI_MakeFace(plane, u - half, u + half, v - half, v + half).Face();
}

/// The parameters on `surface` - a cylinder, a cone, a sphere or a torus - of its point nearest to `p`.
inline gp_Pnt2d qym_uv_on(const Adaptor3d_Surface& surface, const gp_Pnt& p) {
    double u = 0.0;
    double v = 0.0;
    switch (surface.GetType()) {
        case GeomAbs_Cylinder: ElSLib::Parameters(surface.Cylinder(), p, u, v); break;
        case GeomAbs_Cone: ElSLib::Parameters(surface.Cone(), p, u, v); break;
        case GeomAbs_Sphere: ElSLib::Parameters(surface.Sphere(), p, u, v); break;
        default: ElSLib::Parameters(surface.Torus(), p, u, v); break;
    }
    return gp_Pnt2d(u, v);
}

/// A frame from its record: Z = `x cross y`, X = `x`; false when the axes have no length or are parallel.
inline bool qym_ax3(const QymFrame3& frame, gp_Ax3& out) noexcept {
    gp_Dir x;
    gp_Dir y;
    if (!qym_dir(frame.x, x) || !qym_dir(frame.y, y)) return false;
    const gp_Vec z = gp_Vec(x).Crossed(gp_Vec(y));
    if (!(z.Magnitude() > gp::Resolution())) return false;
    out = gp_Ax3(qym_pnt(frame.origin), gp_Dir(z), x);
    return true;
}

/// A transformation from a placement: the axes are the first three columns, the shift the fourth. False when the
/// axes span no volume (`gp_Trsf::SetValues` would throw).
inline bool qym_trsf(const QymPlacement& p, gp_Trsf& out) {
    const gp_Vec x = qym_vec(p.x_axis);
    const gp_Vec y = qym_vec(p.y_axis);
    const gp_Vec z = qym_vec(p.z_axis);
    if (!(std::abs(x.Dot(y.Crossed(z))) > gp::Resolution())) return false;
    out.SetValues(x.X(), y.X(), z.X(), p.shift.x,  //
                  x.Y(), y.Y(), z.Y(), p.shift.y,  //
                  x.Z(), y.Z(), z.Z(), p.shift.z);
    return true;
}

/// A placement from a transformation, the inverse of `qym_trsf`.
inline QymPlacement qym_placement_of(const gp_Trsf& t) noexcept {
    const gp_XYZ shift = t.TranslationPart();
    return QymPlacement{QymVec3{t.Value(1, 1), t.Value(2, 1), t.Value(3, 1)},
                        QymVec3{t.Value(1, 2), t.Value(2, 2), t.Value(3, 2)},
                        QymVec3{t.Value(1, 3), t.Value(2, 3), t.Value(3, 3)},
                        QymVec3{shift.X(), shift.Y(), shift.Z()}};
}

// --- labels ----------------------------------------------------------------------------------------------------------

/// A label with every field zero, the start of every label.
inline QymLabel qym_label_zero() noexcept {
    QymLabel label;
    std::memset(&label, 0, sizeof label);
    return label;
}

/// A number in the order of a walk of a result.
inline QymLabel qym_positional(uint32_t number) noexcept {
    QymLabel label = qym_label_zero();
    label.kind = QymLabelKind::Positional;
    label.index = number;
    return label;
}

/// A face made by an operation, told by places of its recipe.
inline QymLabel qym_role(QymFaceRole role, uint32_t index, uint32_t piece) noexcept {
    QymLabel label = qym_label_zero();
    label.kind = QymLabelKind::Role;
    label.role = role;
    label.index = index;
    label.piece = piece;
    label.source = QymLabelSource::Recipe;
    return label;
}

/// A face made by an operation after the face or edge named `source` (a blend after its edge, a wall after its face).
inline QymLabel qym_role_after(QymFaceRole role, uint32_t index, uint32_t piece, QymName source) noexcept {
    QymLabel label = qym_role(role, index, piece);
    label.source = QymLabelSource::Name;
    label.name = source;
    return label;
}

/// A face swept by a positional edge of a wire: its place in the wire, and the region the wire is.
inline QymLabel qym_role_wire(QymFaceRole role, uint32_t place, uint32_t region) noexcept {
    QymLabel label = qym_role(role, place, region);
    label.source = QymLabelSource::WirePlace;
    return label;
}

/// A name of the document, its order (`qym_named_order`) unknown: it loses every merge to a name of a known order.
inline QymLabel qym_named(QymName name) noexcept {
    QymLabel label = qym_label_zero();
    label.kind = QymLabelKind::Named;
    label.name = name;
    label.index = UINT32_MAX;
    label.piece = UINT32_MAX;
    return label;
}

/// Whether two labels are one: the fields their kind reads are equal.
inline bool qym_same_label(const QymLabel& a, const QymLabel& b) noexcept {
    if (a.kind != b.kind) return false;
    switch (a.kind) {
        case QymLabelKind::Positional: return a.index == b.index;
        case QymLabelKind::Named: return a.name.bits == b.name.bits;
        case QymLabelKind::Role:
            return a.role == b.role && a.index == b.index && a.piece == b.piece && a.source == b.source &&
                   a.name.bits == b.name.bits;
    }
    return false;
}

/// Whether a label comes from a recipe (Named or Role): what an operand other than the first gives its result.
inline bool qym_label_is_recipe(const QymLabel& label) noexcept {
    return label.kind == QymLabelKind::Named || label.kind == QymLabelKind::Role;
}

/// The order of the name a Named label wears, as the naming wrote it beside the name: `index` the node the name was
/// handed out at, `piece` its place within the node (`naming/order.rs`).
inline uint64_t qym_named_order(const QymLabel& label) noexcept {
    return (static_cast<uint64_t>(label.index) << 32U) | static_cast<uint64_t>(label.piece);
}

/// THE MERGE RULE: whether `a` keeps the merged face over `b`. Named over Role over Positional; between two Named
/// labels the earlier name by the order the naming wrote beside it - the face of the base over the face of a boss
/// merged with it, the face the released program kept, so a reference a document it saved holds stays on its face
/// (measured on two named bars united: with the smaller name deciding, 8 of 16 merged walls took the name of the
/// later bar) - then the smaller name; between two of another kind the smaller by (name, role, index, piece), so the
/// rule does not depend on the order of the walk.
inline bool qym_label_wins(const QymLabel& a, const QymLabel& b) noexcept {
    const auto rank = [](const QymLabel& l) noexcept {
        switch (l.kind) {
            case QymLabelKind::Named: return 3;
            case QymLabelKind::Role: return 2;
            case QymLabelKind::Positional: return 1;
        }
        return 0;
    };
    if (rank(a) != rank(b)) return rank(a) > rank(b);
    if (a.kind == QymLabelKind::Named && qym_named_order(a) != qym_named_order(b))
        return qym_named_order(a) < qym_named_order(b);
    if (a.name.bits != b.name.bits) return a.name.bits < b.name.bits;
    if (a.role != b.role) return static_cast<uint32_t>(a.role) < static_cast<uint32_t>(b.role);
    if (a.index != b.index) return a.index < b.index;
    return a.piece < b.piece;
}

// --- the shape a handle points to ------------------------------------------------------------------------------------

/// Labels of the faces or the edges of a shape.
using QymLabels = QymShapeMap<QymLabel>;
/// The label `labels` holds for `s`, or a label with every field zero (no kind) when it holds none.
inline QymLabel qym_label_of(const QymLabels& labels, const TopoDS_Shape& s) {
    const QymLabel* label = labels.Seek(s);
    return label == nullptr ? qym_label_zero() : *label;
}

/// A place per sub-shape: the place of a piece among the pieces of a split face.
using QymPlaces = QymShapeMap<uint32_t>;

/// What a live `QymShape` holds in `magic`: a pointer that does not hold it is no shape of the bridge.
constexpr uint64_t QYM_SHAPE_MAGIC = 0x51594d5348415045ULL;  // "QYMSHAPE"

/// A SHAPE THE BRIDGE HOLDS: the OCCT shape, the label of every face and edge, the records the naming reads once
/// (the pieces of split faces, the free edges of a sheet beside the face they stood against, the labels absorbed by
/// merges), and what is remembered of it. Only `qym_heal_pinched`, `qym_heal_drop_slivers`, `qym_naming_relabel` and
/// `qym_naming_unshare_edges` change a shape in place, and the first two forget what is remembered
/// (`qym_forget_memos`).
struct QymShape {
    uint64_t magic = QYM_SHAPE_MAGIC;
    TopoDS_Shape shape;
    QymLabels faces;
    QymLabels edges;
    /// A piece of a face the operation split -> the label of the face it was cut from, and its place among the
    /// pieces as the history gave it (from 1). Told once by `qym_naming_facts`, cleared by `qym_naming_relabel`.
    QymLabels split_of;
    QymPlaces split_index;
    /// A free edge of a sheet cut out of a body -> the label of the face across its source edge in that body.
    QymLabels beside;
    /// Labels that gave way when faces merged. Cleared by `qym_naming_relabel`.
    std::vector<QymAbsorbedRow> absorbed;
    /// The exact volume once counted: integrated over spline faces it took 1.3-1.6 s on a propeller of 80 faces, and
    /// every node built on a body asked it again.
    mutable std::optional<double> exact_volume;
    /// The volume to a per cent once counted: asked of a body by every blend of it, 20-50 ms a time on 80 faces.
    mutable std::optional<double> rough_volume;
    /// The check of a sound solid once made: 100 ms on 80 faces, asked three times of every blend result.
    mutable std::optional<QymValidity> validity;
    /// The exact box once counted: 0.6 s on 80 faces, 51 of them splines.
    mutable std::optional<Bnd_Box> exact_box;
    /// The faces the operation that made the shape made or trimmed, known once the result passed `qym_result`.
    std::optional<QymShapeSet> fresh;
    /// The contours of the rounding that made the shape asked rolled along their edges and built kept to their surface
    /// (the kernel's `IsLaidOnSurface`: the end of the roll closes on no face). Carried by the shape and by its copy
    /// (`qym_shape_copy`), not handed out beside it as a shell's notes are: a rounding reaches its caller through the
    /// memory of groups, which keeps copies of shapes, and the tries of its size, which keep shapes; edges rounded one
    /// at a time on the body before add the count of that body (`qym_add_contours_laid_on_surface`).
    uint32_t contours_laid_on_surface = 0;

    QymShape() = default;
    QymShape(const QymShape&) = default;
    QymShape& operator=(const QymShape&) = default;
    ~QymShape() { magic = 0; }
};

/// Whether `shape` is a live shape of the bridge. A dangling pointer is not caught for certain; a null one and a
/// pointer to anything else are.
inline bool qym_alive(const QymShape* shape) noexcept { return shape != nullptr && shape->magic == QYM_SHAPE_MAGIC; }

/// Everything remembered of a shape forgotten, after it was changed in place.
inline void qym_forget_memos(QymShape& s) noexcept {
    s.exact_volume.reset();
    s.rough_volume.reset();
    s.validity.reset();
    s.exact_box.reset();
    s.fresh.reset();
}

/// A shape of its own for an algorithm that may write into what it is given: a copy with its surfaces and curves
/// (`BRepBuilderAPI_Copy`) and every label and record carried to the copy's elements. A copy is not the shape in every
/// respect: an edge along the seam of a round face and bounding another face is closed on the round face in the
/// body and not in its copy (measured on a cone with a quarter cut out at its seam), so what reads seams reads them
/// before the copy. Every copy is counted in the tally of the call `cx` (`QymWorkTally`), where one is kept. Defined in
/// `handles.cpp`.
QymShape qym_own_copy(const QymContext& cx, const QymShape& s);
/// THE CURVES OF THE EDGES ON THE PLANES THEY BOUND, stored once on `s`: OCCT keeps none for an edge on a plane and
/// projects the edge again at every ask of its curve on the face - every boolean, classifier and check of a body does.
/// Only on a shape of the caller's own (read from a file, built anew, a copy of its own): the edges are written. The
/// stop of the call `cx` is heard at every face. Defined in `heal.cpp`.
void qym_store_plane_curves(const QymContext& cx, const TopoDS_Shape& s);

/// The work a blend of the kernel did (`ChFi3d_WorkDone`: pairs of stripes, curves hatched, faces read) counted in the
/// tally of the call `cx`, where one is kept.
template <class Maker>
inline void qym_count_blend(const QymContext& cx, const Maker& mk) {
    if (cx.tally == nullptr) return;
    const ChFi3d_WorkDone done = mk.WorkDone();
    cx.tally->blend_pairs.fetch_add(static_cast<uint64_t>(done.StripePairs), std::memory_order_relaxed);
    cx.tally->blend_curves.fetch_add(static_cast<uint64_t>(done.CurvesWalked), std::memory_order_relaxed);
    cx.tally->blend_faces.fetch_add(static_cast<uint64_t>(done.FacesRead), std::memory_order_relaxed);
}

/// One element a lookup by name found: the element, and the place in the list asked of the first name it carries.
struct QymFoundByName {
    TopoDS_Shape element;
    uint32_t place;
    QymName name;
};

/// What a lookup by name found: the elements, in the order of the shape's unique elements, each once however often it
/// is named; `lost.missing` the names asked that no element carries, `lost.held` the elements carrying a name of the
/// document at all, which a refusal of lost names reports.
struct QymByName {
    std::vector<QymFoundByName> found;
    QymLostFacts lost;
};

/// THE ONE LOOKUP OF FACES OR EDGES BY NAME: the elements of `type` (`TopAbs_FACE` or `TopAbs_EDGE`) of `s` whose
/// Named label is one of `names`. Every entry that takes names from its request finds them here.
inline QymByName qym_find_by_name(const QymShape& s, TopAbs_ShapeEnum type, const QymName* names, size_t count) {
    const QymLabels& labels = type == TopAbs_FACE ? s.faces : s.edges;
    QymShapeIndex all;
    TopExp::MapShapes(s.shape, type, all);
    std::vector<bool> met(count, false);
    QymByName out{{}, QymLostFacts{0, 0}};
    for (int i = 1; i <= all.Extent(); ++i) {
        const QymLabel* label = labels.Seek(all(i));
        if (label == nullptr || label->kind != QymLabelKind::Named) continue;
        ++out.lost.held;
        bool taken = false;
        for (size_t k = 0; k < count; ++k) {
            if (names[k].bits != label->name.bits) continue;
            met[k] = true;
            if (!taken) out.found.push_back(QymFoundByName{all(i), static_cast<uint32_t>(k), names[k]});
            taken = true;
        }
    }
    for (const bool m : met)
        if (!m) ++out.lost.missing;
    return out;
}

/// The same over a list of the request.
inline QymByName qym_find_by_name(const QymShape& s, TopAbs_ShapeEnum type, const QymSlice<QymName>& names) {
    return qym_find_by_name(s, type, names.len == 0 ? nullptr : names.ptr, names.len);
}

/// The same for one name.
inline QymByName qym_find_by_name(const QymShape& s, TopAbs_ShapeEnum type, QymName name) {
    return qym_find_by_name(s, type, &name, 1);
}

/// The elements a lookup found, without their places.
inline std::vector<TopoDS_Shape> qym_elements_of(const QymByName& by) {
    std::vector<TopoDS_Shape> out;
    out.reserve(by.found.size());
    for (const QymFoundByName& one : by.found) out.push_back(one.element);
    return out;
}

/// A normal shorter than this (the cross product of the surface's derivatives) is left as it is, not made a unit.
constexpr double QYM_NORMAL_FLOOR = 1e-12;

/// Where a face lies: a point of its surface and the normal there, out of the body.
struct QymFaceMiddle {
    gp_Pnt point;
    gp_Vec normal;

    /// Whether `normal` is a direction: a unit, not the bare cross product of derivatives too short to make one.
    bool has_normal() const { return normal.Magnitude() > QYM_NORMAL_FLOOR; }
};

class BRepOffset_MakeOffset;

/// A skin offset into a solid: how far, and within what tolerance its faces join.
struct QymSkinAsk {
    double by;
    double tolerance;
};

/// THE OFFSET OF `from` ASKED AS A SKIN that closes into a solid - the face or the sheet, its offset copy and the
/// sides, joined by arcs: the one asking of a thickened face, for the thickening of a face and for the wall of a
/// shell made of thickened faces. Run by the caller. Defined in `thicken.cpp`.
void qym_skin_offset_asked(BRepOffset_MakeOffset& mk, const TopoDS_Shape& from, const QymSkinAsk& ask);

/// The point of the surface of `f` at (`u`, `v`) and the normal there, out of the body: what `qym_face_middle` reads
/// at the middle of the bounds, and the check of a wall at points spread over a face.
inline QymFaceMiddle qym_face_at(const TopoDS_Face& f, double u, double v) {
    BRepAdaptor_Surface a(f);
    gp_Pnt c;
    gp_Vec du, dv;
    a.D1(u, v, c, du, dv);
    gp_Vec normal = du.Crossed(dv);
    if (normal.Magnitude() > QYM_NORMAL_FLOOR) normal.Normalize();
    if (f.Orientation() == TopAbs_REVERSED) normal.Reverse();
    return QymFaceMiddle{c, normal};
}

/// THE ONE MIDDLE OF A FACE: the point of its surface at the middle of its parametric bounds and the normal there, out
/// of the body. From the B-rep, not from the triangles: the centre of a curved face taken from its mesh moves with the
/// deflection, and a name or an answer made from it would move when the quality of the drawing is changed. Not the
/// centre of mass either: integrated exactly over a fitted wall it took 1.4 s of an 11.6 s node for 162 faces. Read by
/// the naming facts (`naming.cpp`), the faces asked of a body (`questions.cpp`), the shell (`shell.cpp`), the faces
/// offset (`offset_faces.cpp`), a face replaced by a sheet (`faces_design.cpp`) and the order of the legs of a chamfer
/// (`qym_leg_faces`).
inline QymFaceMiddle qym_face_middle(const TopoDS_Face& f) {
    double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
    BRepTools::UVBounds(f, u0, u1, v0, v1);
    return qym_face_at(f, 0.5 * (u0 + u1), 0.5 * (v0 + v1));
}

/// Whether the round face `face` on `cylinder` faces away from its axis - the outside of a shaft or of the round of an
/// outer edge - rather than towards it, as the wall of a hole does; told by its normal at its middle
/// (`qym_face_middle`). Read by the shell (`shell.cpp`) and the faces offset (`offset_faces.cpp`).
inline bool qym_faces_out(const TopoDS_Face& face, const gp_Cylinder& cylinder) {
    const QymFaceMiddle middle = qym_face_middle(face);
    const gp_Dir axis = cylinder.Axis().Direction();
    const gp_Vec v(cylinder.Location(), middle.point);
    const gp_Vec radial = v - gp_Vec(axis) * v.Dot(gp_Vec(axis));
    return middle.normal.Dot(radial) > 0.0;
}

/// THE NORMAL OF A FACE'S SURFACE AT THE MIDDLE OF THE SURFACE'S OWN PARAMETER BOUNDS, out of the body: the face's
/// trimming is not read (`BRepAdaptor_Surface(f, false)`), so an unbounded direction gives its middle 0 (a
/// cylinder at u = pi, v = 0). This is the normal the face card writes; for a curved face it is not the normal at
/// `qym_face_middle` (a quarter round of a fillet points elsewhere). A zero vector when the derivatives give no normal
/// or the surface cannot be evaluated there.
inline gp_Vec qym_surface_normal(const TopoDS_Face& f) {
    try {
        OCC_CATCH_SIGNALS
        BRepAdaptor_Surface a(f, false);
        gp_Pnt c;
        gp_Vec du, dv;
        a.D1(0.5 * (a.FirstUParameter() + a.LastUParameter()), 0.5 * (a.FirstVParameter() + a.LastVParameter()), c, du,
             dv);
        gp_Vec normal = du.Crossed(dv);
        if (normal.Magnitude() <= QYM_NORMAL_FLOOR) return gp_Vec(0.0, 0.0, 0.0);
        normal.Normalize();
        if (f.Orientation() == TopAbs_REVERSED) normal.Reverse();
        return normal;
    } catch (...) {
        return gp_Vec(0.0, 0.0, 0.0);
    }
}

/// How near two components of normals on one axis are to be alike, as a share of a unit normal: the faces of a body
/// built square stand on the axes to the last bits, and a share of 1e-9 is far below any face a person turns.
constexpr double QYM_AXIS_ALIKE = 1e-9;

/// The two faces of an edge, the one a first leg lies on first.
struct QymLegFaces {
    TopoDS_Face first;
    TopoDS_Face second;
};

/// THE FACES OF AN EDGE IN THE ORDER OF ITS LEGS, BY THE AXES: the face whose normal at its middle
/// (`qym_face_middle`) stands nearest the Z axis (the largest |n.Z|) takes the first leg, then the nearest the Y axis,
/// then the X axis; faces alike on all three, or a face whose middle gives no normal, keep the order of the walk.
/// Read by the asymmetric chamfer (`blend.cpp`) and the chamfer a blend is limited by (`blend_limit.cpp`), so both lay
/// one leg on one face. Reported behaviour: by the walk of the body the four edges of the top of a cube took their two
/// legs in no order.
inline QymLegFaces qym_leg_faces(const QymShapeList& faces) {
    const TopoDS_Face a = TopoDS::Face(faces.First());
    const TopoDS_Face b = TopoDS::Face(faces.Last());
    try {
        OCC_CATCH_SIGNALS
        const QymFaceMiddle ma = qym_face_middle(a);
        const QymFaceMiddle mb = qym_face_middle(b);
        if (!ma.has_normal() || !mb.has_normal()) return QymLegFaces{a, b};
        const gp_Vec& na = ma.normal;
        const gp_Vec& nb = mb.normal;
        for (const gp_Vec axis : {gp_Vec(0, 0, 1), gp_Vec(0, 1, 0), gp_Vec(1, 0, 0)}) {
            const double ka = std::abs(na.Dot(axis));
            const double kb = std::abs(nb.Dot(axis));
            if (std::abs(ka - kb) > QYM_AXIS_ALIKE) return ka > kb ? QymLegFaces{a, b} : QymLegFaces{b, a};
        }
    } catch (...) {
    }
    return QymLegFaces{a, b};
}

/// THE FACES OF AN EDGE IN THE ORDER OF ITS LEGS FOR `tag`: by the axes ([`qym_leg_faces`]) for a side named by
/// the axes or a face picked by hand, by the walk of the body for a side named as the released program laid it (a
/// chamfer of a file of schema 2 with no face chosen); the other face first for a second side.
inline QymLegFaces qym_reference_pair(const QymShapeList& faces, QymReferenceFaceTag tag) {
    const bool walk = tag == QymReferenceFaceTag::FirstByWalk || tag == QymReferenceFaceTag::SecondByWalk;
    QymLegFaces legs =
        walk ? QymLegFaces{TopoDS::Face(faces.First()), TopoDS::Face(faces.Last())} : qym_leg_faces(faces);
    if (tag == QymReferenceFaceTag::SecondSide || tag == QymReferenceFaceTag::SecondByWalk) {
        std::swap(legs.first, legs.second);
    }
    return legs;
}

/// Hand a made object out: `Ok` with `*out` set, or `KernelFault` when there is nothing to hand ("success with nothing
/// returned" is never `Ok`).
template <class T>
inline QymStatus qym_hand_out(std::unique_ptr<T> made, T** out, const char* where) noexcept {
    if (!made) return qym_fault(where, "the work succeeded and returned nothing");
    *out = made.release();
    return qym_ok();
}

// --- row lists -------------------------------------------------------------------------------------------------------

/// A LIST OF ROWS an entry hands out: the kind and size of its rows and the rows, kept alive by `keep`.
struct QymRows {
    QymRowKind kind;
    size_t row_size;
    size_t count;
    const void* data;
    std::shared_ptr<const void> keep;
};

/// The kind of rows a record makes; a record with no kind here cannot be handed out as rows.
template <class Row>
struct QymRowKindOf;
template <>
struct QymRowKindOf<uint8_t> { static constexpr QymRowKind kind = QymRowKind::Byte; };
template <>
struct QymRowKindOf<QymPoint3> { static constexpr QymRowKind kind = QymRowKind::Point; };
template <>
struct QymRowKindOf<QymLabel> { static constexpr QymRowKind kind = QymRowKind::Label; };
template <>
struct QymRowKindOf<QymName> { static constexpr QymRowKind kind = QymRowKind::Name; };
template <>
struct QymRowKindOf<QymSolidRow> { static constexpr QymRowKind kind = QymRowKind::Solid; };
template <>
struct QymRowKindOf<QymFaceRow> { static constexpr QymRowKind kind = QymRowKind::Face; };
template <>
struct QymRowKindOf<QymPieceSideRow> { static constexpr QymRowKind kind = QymRowKind::PieceSide; };
template <>
struct QymRowKindOf<QymFaceTriedRow> { static constexpr QymRowKind kind = QymRowKind::FaceTried; };
template <>
struct QymRowKindOf<QymCurvatureRow> { static constexpr QymRowKind kind = QymRowKind::Curvature; };
template <>
struct QymRowKindOf<QymLegRow> { static constexpr QymRowKind kind = QymRowKind::LegFace; };
template <>
struct QymRowKindOf<QymRibbonRow> { static constexpr QymRowKind kind = QymRowKind::Ribbon; };
template <>
struct QymRowKindOf<uint32_t> { static constexpr QymRowKind kind = QymRowKind::Place; };

/// The rows of `rows` as a list to hand out with `qym_hand_out`.
template <class Row>
std::unique_ptr<QymRows> qym_rows_of(std::vector<Row> rows) {
    auto held = std::make_shared<const std::vector<Row>>(std::move(rows));
    const void* data = held->empty() ? nullptr : static_cast<const void*>(held->data());
    return std::unique_ptr<QymRows>(new QymRows{QymRowKindOf<Row>::kind, sizeof(Row), held->size(), data, held});
}

// --- booleans and what OCCT shares across the process ----------------------------------------------------------------

/// The parallel switch of the session set on an algorithm of `BOPAlgo_Options` before its work: a boolean written as
/// an expression (`BRepAlgoAPI_Cut(a, b)`) has done its work in its constructor and cannot take it, so every boolean
/// of bodies of the bridge is an object built through these helpers (a section, which makes no body, is configured
/// by this and built apart). Measured with the switch: a boolean took 81 % of the
/// rebuild of the scenario document, which went from 20.3 s to 17.2 s.
template <class Algo>
inline void qym_configure(Algo& algo, const QymContext& cx) {
    algo.SetRunParallel(cx.parallel == QymParallel::Pool);
}

/// Solid, sheet or empty. Defined in `questions.cpp`.
QymBodyKind qym_kind_of(const TopoDS_Shape& s);

/// WHETHER A BOOLEAN CAME CLEAN: a body, with no face a crack narrower than the weld and no tolerance past `ceiling`.
/// Defined in `boolean.cpp`.
bool qym_came_clean(const QymContext& cx, const TopoDS_Shape& s, double ceiling);

/// Whether a boolean left no body or a face a crack narrower than the weld: what a run with the gaps of the weld closed
/// mends. Defined in `boolean.cpp`.
bool qym_cracked(const QymContext& cx, const TopoDS_Shape& s);

/// The ceiling of the tolerance of a boolean's result: the ceiling of a result, or the largest tolerance an operand
/// held where that is wider (a body read from a file), as a heal measures it. Defined in `boolean.cpp`.
double qym_boolean_ceiling(const QymContext& cx, const QymShapeList& args, const QymShapeList& tools);

/// WHETHER A BOOLEAN CLOSES THE GAPS OF THE WELD: kept as the shapes stand - every boolean inside an operation, its
/// tools made by it (a thread, a wall, the tools of a blend, a split) - or welded where the exact one left no body or a
/// crack: the boolean of the bodies a person joins, cuts or repeats. Every boolean welded, the probes of threads took
/// 775 s against 486 s kept: the search for a crack over every face of every boolean and the second build of every
/// ring that misses its body; the booleans of a person, a few a rebuild, carry it.
enum class QymGaps { Kept, Welded };

/// THE BOOLEAN OVER LISTS - every argument intersected once, which is how a grid of holes is cut and a pattern united
/// (a chain of pairwise unions on a hollow conical part came out empty at the third, and order-dependent beside it) -
/// and built again with the gaps of the weld closed where the exact one left no body or a crack (`qym_cracked`); the
/// welded one stands only where it comes clean itself (`qym_came_clean`), else the exact one is built once more. True
/// when there is a result to take; the algorithm stays with the caller, whose history carries the labels. Kept
/// (`QymGaps`), the exact boolean alone. Faces within a hair of one another: a wall of a block standing 2e-5 off a face
/// of the tool cut 8 faces and 500.0010 mm^3 exact, 6 and 500 welded. Gaps closed always spoil what the exact boolean
/// gets right (a ball sunk 2e-5 into a block came out two bodies, tolerances up to 2.3e-2); tried after it, 233 of 256
/// cases measured came right against 184, none lost.
template <class Algo>
inline bool qym_boolean_many(Algo& algo, const QymContext& cx, const QymShapeList& args, const QymShapeList& tools,
                             QymGaps gaps) {
    // a build clears what the run before it left (`BRepAlgoAPI_BuilderAlgo::Build`); NON-DESTRUCTIVE: the algorithm
    // writes into no shape it is handed - a sub-shape it would change is copied first - so the bodies held, which other
    // threads read, are handed as they are and no whole body is copied before a boolean (a pattern of 10 copied the
    // growing body twice a copy)
    const auto run = [&](double fuzzy) {
        algo.SetNonDestructive(true);
        algo.SetFuzzyValue(fuzzy);
        algo.SetArguments(args);
        algo.SetTools(tools);
        qym_configure(algo, cx);
        // a stop asked of the call is heard inside the boolean: it ends there, and no welded run follows it
        occ::handle<QymProgress> progress = new QymProgress(cx.stop);
        algo.Build(progress->Start());
        if (algo.HasError(STANDARD_TYPE(BOPAlgo_AlertUserBreak))) throw QymStopped();
        return algo.IsDone() && !algo.Shape().IsNull();
    };
    const bool exact = run(0.0);
    if (gaps == QymGaps::Kept) return exact;
    // a tolerance past the ceiling the welded run does not mend - it widens tolerances - so only no body or a crack
    // sends the boolean round again
    if (exact && !qym_cracked(cx, algo.Shape())) return true;
    const double ceiling = qym_boolean_ceiling(cx, args, tools);
    const bool exact_body = exact && qym_kind_of(algo.Shape()) != QymBodyKind::Empty;
    const bool welded = run(cx.tolerances.weld);
    if (welded && qym_came_clean(cx, algo.Shape(), ceiling)) return true;
    // no body either way - two bodies that only touch, a ring of a thread that misses - is what the welded run left
    // too: the exact one is built once more only where it made a body to stand
    if (!exact_body && (!welded || qym_kind_of(algo.Shape()) == QymBodyKind::Empty)) return welded;
    return run(0.0);
}

/// One boolean of two shapes, as [`qym_boolean_many`] of one each.
template <class Algo>
inline bool qym_boolean(Algo& algo, const QymContext& cx, const TopoDS_Shape& base, const TopoDS_Shape& tool,
                        QymGaps gaps) {
    QymShapeList args;
    QymShapeList tools;
    args.Append(base);
    tools.Append(tool);
    return qym_boolean_many(algo, cx, args, tools, gaps);
}

/// How a cutter is handed to a splitter.
enum class QymCutterAs {
    /// Each face of it a tool of its own: a compound of faces that need not meet (a plane's section, the faces a run
    /// goes up to).
    Faces,
    /// The shape whole: a sheet or a tool body whose own pieces the caller reads back by it.
    Whole,
};

/// `body` SPLIT BY `cutter` (`BRepAlgoAPI_Splitter`, the exact boolean), the cutter handed as `as`: the one setup of a
/// splitter, for a body split by a plane, a tool ended by the faces it runs to, a body trimmed by a tool and a body
/// grown to a sheet. True when the splitter gave a result with no error.
template <class Splitter>
inline bool qym_split_by(Splitter& algo, const QymContext& cx, const TopoDS_Shape& body, const TopoDS_Shape& cutter,
                         QymCutterAs as) {
    QymShapeList args;
    QymShapeList tools;
    args.Append(body);
    if (as == QymCutterAs::Whole) {
        tools.Append(cutter);
    } else {
        for (TopExp_Explorer ex(cutter, TopAbs_FACE); ex.More(); ex.Next()) tools.Append(ex.Current());
    }
    return qym_boolean_many(algo, cx, args, tools, QymGaps::Kept) && !algo.HasErrors();
}

/// Corner `k` (0..8) of the box from `lo` to `hi`: the bits of `k` pick the high side along X, Y and Z.
inline gp_Pnt qym_box_corner(const gp_Pnt& lo, const gp_Pnt& hi, int k) {
    return gp_Pnt((k & 1) != 0 ? hi.X() : lo.X(), (k & 2) != 0 ? hi.Y() : lo.Y(), (k & 4) != 0 ? hi.Z() : lo.Z());
}

/// How far a tool runs past a far end it must reach - the far side of a body a cut goes through, the face a run goes up
/// to, the far side of a body a through hole goes through: 1 % of the span it runs, at least 0.05 mm. A cut exactly as
/// deep as the wall then cuts through, while an honest pocket keeps its depth, and the bottom of a drill never stands
/// on a face of the body.
constexpr double QYM_PAST_SHARE = 0.01;
constexpr double QYM_PAST_LEAST = 0.05;

/// THE MARGIN PAST A FAR END for a run of `span` (see [`QYM_PAST_SHARE`]).
inline double qym_past(double span) {
    return std::max(span * QYM_PAST_SHARE, QYM_PAST_LEAST);
}

/// WHAT OCCT KEEPS FOR THE WHOLE PROCESS, so one thread at a time may work it; each is locked apart.
enum class QymShared {
    /// Every reader and writer of STEP and IGES: they share the framework each kind sets up once and its parameters.
    /// Measured: an IGES and a STEP reader made at one moment died in `MoniTool_TypedValue`, 1 run of 25.
    Exchange,
};

/// One thread at a time on what `what` names, while the guard lives; recursive. Defined in `signals.cpp`.
std::unique_lock<std::recursive_mutex> qym_alone(QymShared what);

/// THE WORK `work` ONE THREAD AT A TIME ON WHAT `what` NAMES, the lock let go however the work ends. A fault inside
/// OCCT is converted by a jump to the nearest handler of signals, which skips every destructor between: a lock held
/// across that jump stayed held, and every later call on it waited forever (measured on the examples of schema 2 with
/// OCCT 8.0.1: three roundings waiting on the lock of blends, no thread holding it). The handler is set inside the
/// lock, and the failure rethrown once the lock is let go. The one door every lock of `QymShared` is held through.
template <class Work>
inline auto qym_locked(QymShared what, Work&& work) -> decltype(work()) {
    std::exception_ptr failed;
    {
        const std::unique_lock<std::recursive_mutex> alone = qym_alone(what);
        try {
            OCC_CATCH_SIGNALS
            return work();
        } catch (...) {
            failed = std::current_exception();
        }
    }
    std::rethrow_exception(failed);
}

// --- the door a result is named through (naming.cpp) -----------------------------------------------------------------

/// How the labels of an operand are carried: the first operand (the body worked on) gives every label; any other
/// gives its Named and Role labels only, a Positional number meaning something inside its own body alone.
enum class QymCarry { Everything, RecipeOnly };

/// An operand of an operation: its shape, how its labels are carried, and the word a diagnosis tells it by.
struct QymOperand {
    const QymShape* body;
    QymCarry carry;
    const char* tag;
};

/// The next Positional numbers of a result in the making, faces and edges apart.
struct QymCounters {
    uint32_t faces;
    uint32_t edges;
};

/// One label given to a face an operation generated from one source: the first piece takes `label`, every further
/// piece of the same source (a blend surface the kernel split, a wall swept along a path of several runs) is recorded
/// as piece `piece` of it and is numbered by the door of the result.
inline void qym_give_piece(QymShape& made, const TopoDS_Shape& face, const QymLabel& label, uint32_t& piece) {
    if (piece == 0) {
        made.faces.Bind(face, label);
    } else {
        made.faces.UnBind(face);
        made.split_of.Bind(face, label);
        made.split_index.Bind(face, piece);
    }
    ++piece;
}

/// What the recipe labels itself in a result in the making (a blend surface after its edge, the wall of a hole):
/// called after the operands' labels are carried and before Positional numbers are handed out.
using QymRecipe = std::function<void(QymShape& made, QymCounters& next)>;

/// The label of a face an operation generates from a labelled face (a shell's wall after its outer face); false where
/// the generated face continues its source and takes its label.
using QymGenerated = std::function<bool(const QymLabel& from, QymLabel& made)>;

/// Whether faces a union leaves split along its seam are merged into one (`ShapeUpgrade_UnifySameDomain`), the
/// labels that gave way recorded as absorbed.
enum class QymUnify { Keep, Merge };

/// THE MERGING OF FACES ON ONE SURFACE AND EDGES ON ONE LINE of `in`, built: coplanar faces and collinear edges joined
/// within the merging tolerance (1e-4 mm and 1e-4 rad: real models carry about 1e-5 of noise, so only noise merges),
/// the shapes of `keep` (null for none) left standing. The monolith after a boolean (`qym_unify`) and the gluing of
/// the pieces of a face cut opposite its seam (`blend_seams.cpp`) merge through it; the caller carries its labels
/// through the history. An edge where a surface not periodic that way meets itself is never merged away. Defined in
/// `naming_merge.cpp`.
occ::handle<ShapeUpgrade_UnifySameDomain> qym_merge_same_domain(const TopoDS_Shape& in, const QymShapeSet* keep);

/// The faces of `q` on one surface and its edges on one line merged in place, labels carried: what a result built with
/// `QymUnify::Merge` gets, for a builder that merges after its last step rather than in it. Defined in `naming.cpp`.
void qym_unify(QymShape& q);

/// What the result of an operation is made of.
struct QymResultSpec {
    std::vector<QymOperand> operands;
    QymGenerated generated;
    QymUnify unify = QymUnify::Keep;
    QymRecipe recipe;
};

/// THE RESULT OF AN OPERATION WITH ITS LABELS: `res` built by `history` as `spec` says, every face and edge labelled
/// (carried, generated, by the recipe, or Positional), split pieces recorded, free edges of a sheet noted beside.
/// Null when `res` is null. The one door a shape made of others lands through. Defined in `naming.cpp`.
std::unique_ptr<QymShape> qym_result(QymHistory& history, const TopoDS_Shape& res, const QymResultSpec& spec);

/// A SHAPE NO HISTORY LEADS TO (a primitive, a plate, a file read, a compound of pieces already labelled): what the
/// recipe labels keeps its label, the rest is numbered in the order of the shape. Null when `s` is null. Defined in
/// `naming.cpp`.
std::unique_ptr<QymShape> qym_born(const TopoDS_Shape& s, const QymRecipe& recipe = {});

/// Note, for every free edge of `taken` (faces cut out of `body`), the label of the face across its source edge in
/// `body`, into `beside`. Defined in `naming.cpp`; used by the copy and offset of faces.
void qym_note_beside(const QymShape& body, const TopoDS_Shape& taken, QymHistory& made, QymLabels& beside);

// --- what more than one file builds with -----------------------------------------------------------------------------

/// One edge of a profile built in the world, and the label of the face it sweeps.
struct QymBuiltEdge {
    TopoDS_Edge edge;
    QymLabel label;
};

/// One loop of a profile built in the world.
struct QymBuiltLoop {
    TopoDS_Wire wire;
    std::vector<QymBuiltEdge> edges;
};

/// A profile built in the world: the outer loop counter-clockwise about the plane's normal, the holes clockwise.
struct QymBuiltWire {
    QymBuiltLoop outer;
    std::vector<QymBuiltLoop> holes;
};

/// THE ONE READER OF A PROFILE WIRE: `wire` lifted onto `plane`, its version checked (`WireVersion`), edges of no
/// length dropped, ends welded within the context's `profile_weld`, loops oriented, each edge labelled for `role` -
/// a `QymEdgeRoleTag::Named` edge `qym_role(role, face, 0)`, a positional one `qym_role_wire(role, place, region)`.
/// Defined in `build.cpp`; read by the regions of the profile tools and by the helix. A sweep path and a section of a
/// loft need not close and are read by the reader of chains (`qym_chain_build`, `build.hpp`).
QymStatus qym_wire_build(const QymContext& cx, const gp_Ax3& plane, const QymWire& wire, QymFaceRole role,
                         uint32_t region, QymBuiltWire& out);

/// The exact volume, remembered; its faces integrated on the threads of the pool when `lanes` is the pool. Defined in
/// `questions.cpp`.
double qym_exact_volume(const QymShape& s, QymParallel lanes);

/// The exact volume of one solid, read off the shape alone: no memo of a body is read or written, so a shape held and
/// read by other threads is measured as it stands. Defined in `questions.cpp`.
double qym_solid_volume(const TopoDS_Shape& solid, QymParallel lanes);
/// The exact volume of the solids of `shape`, each by `qym_solid_volume`, read off the shape alone: no memo is written.
double qym_solids_volume(const TopoDS_Shape& shape, QymParallel lanes);
/// The volume to the share `cx` names (`tol::ROUGH_VOLUME`), remembered; a solid whose reading claims a larger error
/// is taken exactly. Defined in `questions.cpp`.
double qym_rough_volume(const QymShape& s, const QymContext& cx);
/// Whether the shape is a sound solid, remembered; its sub-shapes checked on the pool with `QymParallel::Pool`. Defined
/// in `questions.cpp`.
QymValidity qym_validity(const QymShape& s, QymParallel lanes);
/// WHETHER A SHAPE IS SOUND: the kernel's check of it, on the pool with `QymParallel::Pool`, and every shell of every
/// solid closed - the one check of soundness, for a shape not yet held as a `QymShape` and through `qym_validity` for
/// one that is. Defined in `questions.cpp`.
bool qym_sound(const TopoDS_Shape& s, QymParallel lanes);
/// THE SECOND LEG OF A BEVEL OF `leg` AT `angle` FROM ITS REFERENCE FACE, across an edge whose two faces have their
/// normals `apart` (radians): leg sin(angle) / sin(apart - angle), the side on the other face of the triangle the bevel
/// cuts - the interior angle of a convex edge is pi - apart, the wedge of air at a concave one alike. None where the
/// bevel does not reach the other face: `angle` at or past `apart`. One formula for the bevel's reach, its refusal and
/// its exact construction at the limit (the kernel's own, `ChFiKPart_ComputeData_ChAsymPlnPln`): a block's edge
/// bevelled 2 at 20 deg across faces 45 deg apart (an edge of 135 deg) cuts 1.618577 on the other face, as the formula.
inline std::optional<double> qym_second_leg(double leg, double angle, double apart) {
    const double across = std::sin(apart - angle);
    if (!(across > 0.0)) return std::nullopt;
    return leg * std::sin(angle) / across;
}

/// Two faces whose normals at the middle of their edge agree to this cosine meet smoothly, and two edges whose
/// directions away from a vertex are this near opposite run on from one another: about 1.5 deg. Read by the listing of
/// edges (`mesh.cpp`), the rounding by a chord (`blend_chord.cpp`) and the run-out of a rounding (`blend_runout.cpp`:
/// the edges going on from the end of an edge of a tee of two cylinders of one radius run on from it exactly, a sharp
/// corner of a block stands 90 deg off).
constexpr double QYM_SMOOTH_COSINE = 0.99965;
/// The tolerance of the derivatives a normal or a curvature of a surface at a point is read with (`GeomLProp_SLProps`).
constexpr double QYM_NORMAL_TOLERANCE = 1e-6;
/// Where the point `mid` at parameter `t` of edge `ed` stands on face `fc`, as (u, v) of its surface: off the edge's
/// curve on that face where `t` lies in its range, else by projecting `mid`; false where it was not found. Defined in
/// `mesh.cpp`; read by the listing of edges and the curvature across an edge (`questions_curvature.cpp`).
bool qym_mid_on_face(const TopoDS_Edge& ed, const TopoDS_Face& fc, double t, const gp_Pnt& mid, gp_Pnt2d& uv);
/// AN EDGE A BLEND CAN RUN ALONG: not the point of a pole (no line at all), not the seam of a round face (the face
/// meets itself there, nothing to round), and with a face on either side. Handed to the kernel, the bevel of every edge
/// of a ball cut by a quarter crashed the program outright (SIGSEGV in the corner of three bevels at the pole). An edge
/// closed on one of its faces and bounding another is still an edge: the cut lying along a seam leaves one so, and
/// that is what the moving of seams is for. Read by the blends (`blend*.cpp`) and the curvature across an edge
/// (`questions_curvature.cpp`).
inline bool qym_bladeable(const TopoDS_Edge& e, const QymShapeAncestors& e2f) {
    if (BRep_Tool::Degenerated(e) || !e2f.Contains(e)) return false;
    const QymShapeList& faces = e2f.FindFromKey(e);
    return faces.Extent() == 2 && !faces.First().IsSame(faces.Last());
}
/// THE TIGHTEST RADIUS OF `face` TOWARD THE SIDE A WALL OF SIGNED `offset` GOES - inward (offset below nought) where
/// the face bends away from its outward normal, as a convex rounding does; outward where it bends toward it, as a
/// concave one does - read across the face at stations; none where it does not bend that way. The one measure of how
/// thick a wall turns a face inside out, read by the diagnosis of a shell and by the shell's taking off of the
/// roundings a wall swallows. Defined in `questions.cpp`.
std::optional<double> qym_tightest_toward(const TopoDS_Face& face, double offset);
/// The normal of face `fc` out of the body at the point `mid` at parameter `t` of edge `ed`, or false where it has
/// none there. Defined in `mesh.cpp`.
bool qym_normal_at(const TopoDS_Edge& ed, const TopoDS_Face& fc, double t, const gp_Pnt& mid, gp_Dir& out);

/// THE PARAMETER OF THE MIDDLE OF AN EDGE: the point at half its length, the one middle the listing, picking and naming
/// order use; the middle of its parameters where the length cannot be walked.
double qym_half_length_parameter(const TopoDS_Edge& ed);  // defined in `mesh.cpp`
/// Whether the two faces of `ed` meet smoothly at its parameter `t`, point `mid`: their normals there within
/// `QYM_SMOOTH_COSINE` - the smooth junction an edge list says, which no blend takes. Defined in `mesh.cpp`.
bool qym_meets_smoothly(const TopoDS_Edge& ed, const QymShapeList& faces, double t, const gp_Pnt& mid);
/// Every shell of every solid of `s` closed: no edge borders one face only. Defined in `questions.cpp`.
bool qym_solids_closed(const TopoDS_Shape& s);


/// The number of distinct sub-shapes of `type` in `s`.
inline uint32_t qym_count(const TopoDS_Shape& s, TopAbs_ShapeEnum type) {
    QymShapeIndex all;
    TopExp::MapShapes(s, type, all);
    return static_cast<uint32_t>(all.Extent());
}

/// Pinched faces resolved in place, labels kept; how many faces changed. The low-level builders it takes faces apart
/// with run on the session's parallel switch (`cx.parallel`). Defined in `heal.cpp`; also run by an operation that
/// reshapes its result after `qym_result` (a blend after a seam moved).
uint32_t qym_heal_pinched_faces(const QymContext& cx, QymShape& s);

/// What a heal checks of what it gives back.
enum class QymHealCheck {
    /// Nothing: a heal before an operation, turning faces and wires the right way round.
    Nothing,
    /// The check of the kernel, and the volume moved by no more than a millionth: a heal of what an operation handed
    /// back, which mends what is turned wrong and refuses what it would have to reshape.
    KeepingVolume,
    /// The full check with its words, and every shell of a solid closed: the heal of a result at the door.
    Sound,
};

/// What went wrong with a heal.
enum class QymHealFault {
    /// Nothing: the shape is healed.
    None,
    /// Nothing is left.
    Empty,
    /// The check still refuses it.
    Broken,
    /// A shell of a solid is left open.
    Open,
    /// The heal moved the volume.
    Moved,
    /// The heal left a tolerance above the ceiling of a result (`QymTolerances::held`) and above what it was handed.
    OverCeiling,
};

/// A heal asked: what names it in a diagnosis, how its record is read, and what it checks.
struct QymHealAsk {
    const char* tag;
    QymRepairAsk history;
    QymHealCheck check;
};

/// A heal done: the healed shape, or null with what went wrong, the words of the check, the tolerance it left and the
/// ceiling it was held to.
struct QymHealed {
    std::unique_ptr<QymShape> shape;
    QymHealFault fault = QymHealFault::None;
    std::string words;
    double tolerance = 0.0;
    double ceiling = 0.0;
};

/// THE ONE HEAL OF A SHAPE (`ShapeFix_Shape`), on a copy, its labels carried through the record of the repair, and the
/// pieces a recipe recorded where the record is read face by face; checked as `ask.check` says, and, where it checks
/// at all, never leaving a tolerance above the ceiling of a result (`cx.tolerances.held`) or above what the shape held
/// when handed, the wider. Defined in `heal.cpp`; run by the door of a result (`qym_heal_fix`), the blends and the
/// draft on what the kernel hands back, and a blend whose seam was moved before it is built.
QymHealed qym_healed(const QymContext& cx, const QymShape& made, const QymHealAsk& ask);

/// The narrowest a crack is ever taken to be: a rounding at its limiting case leaves a strip 4e-8 wide, a triangle of
/// a mesh as small as 2e-4 mm^2 is 1e-2 wide.
constexpr double QYM_CRACK_WIDTH_FLOOR = 1e-5;

/// THE CRACKS OF A SHAPE TAKEN OUT IN PLACE: faces narrower than `width` (at least `QYM_CRACK_WIDTH_FLOOR`) removed,
/// their neighbours meeting where they met, kept only where the shape comes out sound, with fewer faces and its volume;
/// how many faces went, or nothing where the labels could not be carried. Defined in `heal.cpp`; run by the door of a
/// result (`qym_heal_drop_slivers`) and by a blend that hands back a face eaten down to nothing.
[[nodiscard]] std::optional<uint32_t> qym_drop_slivers(const QymContext& cx, QymShape& s, double width);

/// The refusal `ToleranceOverCeiling` of a heal that left a tolerance past its ceiling, `step` naming where. Defined
/// in `heal.cpp`.
QymStatus qym_over_ceiling(const QymHealed& healed, const char* step);

/// THE CEILING OF THE TOLERANCE OF A RESULT MADE OF `source`: the ceiling of a result (`QymTolerances::held`), or what
/// `source` held where that is wider already (a body read from a file) - no operation buys its result with a tolerance
/// past both. Defined in `heal.cpp`.
double qym_tolerance_ceiling(const QymContext& cx, const TopoDS_Shape& source);

/// The refusal `ToleranceOverCeiling` of a result left at `tolerance` past `ceiling`, `step` and `what` naming where
/// and what. Defined in `heal.cpp`.
QymStatus qym_refuse_over_ceiling(double tolerance, double ceiling, const char* step, const char* what);

/// A COPY OF `source` HELD TO THE CEILING OF A RESULT: every tolerance of its elements limited to `tol::HELD`, the
/// shape not checked - what an operation refused on a loose body is tried on, to tell whether the looseness is the
/// cause. Defined in `heal.cpp`.
QymShape qym_held_copy(const QymContext& cx, const QymShape& source);

/// Whose tolerance stands past the ceiling: the result an operation made, or the body it was handed.
enum class QymPastWhose { Result, Body };

/// A tolerance past the ceiling a result may hold: whose, how wide, and the ceiling.
struct QymPastCeiling {
    QymPastWhose whose;
    double tolerance;
    double ceiling;
};

/// THE REFUSAL OF A TOLERANCE PAST THE CEILING: `ToleranceOverCeiling` of a result, `BodyTooLoose` of the body handed
/// (the work builds on its copy held to the ceiling), `step` and `what` naming where and what. Defined in `heal.cpp`.
QymStatus qym_refuse_past_ceiling(const QymPastCeiling& past, const char* step, const char* what);

/// The largest tolerance of the vertices, edges and faces of `s`, mm. Defined in `questions.cpp`.
double qym_largest_tolerance(const TopoDS_Shape& s);

/// The farthest any curve of an edge of `face` stands off the face it bounds, mm: the 3D curve against its curve on the
/// face, read at the stations OCCT checks a tolerance by - a curve laid within its tolerance yet far off its face
/// leaves the tolerance a lie. Defined in `questions.cpp`.
double qym_largest_curve_off_face(const TopoDS_Face& face);

/// The farthest any curve of an edge stands off a face of `s` it bounds ([`qym_largest_curve_off_face`]), mm, the faces
/// measured side by side on the pool's threads where `lanes` gives them. Defined in `questions.cpp`.
double qym_largest_curve_off(const TopoDS_Shape& s, QymParallel lanes);

/// Whether face `f` is a crack: under 1e-3 mm^2 of area (or a thousand widths) and narrower than `width` - twice its
/// area over the length of its border. Counted in the tally of `cx` when the face is integrated for it. Defined in
/// `heal.cpp`.
bool qym_crack_face(const QymContext& cx, const TopoDS_Shape& f, double width);

/// Whether a face is flat and every edge of it straight. Defined in `flat.cpp`.
bool qym_flat_and_straight(const TopoDS_Face& face);

/// A flat face of straight edges by its corners: its area along its normal out of the body, a corner of it, the length
/// of its border, and how far its corners may stand off its edges (the largest tolerance of its vertices).
struct QymFlatFace {
    gp_XYZ area;
    gp_XYZ on;
    double border;
    double off;
};

/// The measures of a flat face of straight edges; none for any other. Defined in `flat.cpp`.
std::optional<QymFlatFace> qym_flat_face(const TopoDS_Face& face);

/// The volume of a solid whose every face is flat with straight edges, by its corners, taken about `origin` as the
/// integration takes it; none for any other. Defined in `flat.cpp`.
std::optional<double> qym_flat_volume(const TopoDS_Shape& solid, const gp_Pnt& origin);

/// A closed solid turned to face out (`BRepLib::OrientClosedSolid`): a shell built inside out holds a negative volume.
/// Defined in `heal.cpp`; run by every operation that makes a solid of a shell with no repair of its own.
void qym_face_out(TopoDS_Solid& solid);

/// THE BLOB OF A BODY: its bytes with the labels of its faces and edges, as a document keeps it (`qym_blob_write`).
/// Defined in `blob.cpp`; written for each solid of a file read as well.
std::vector<uint8_t> qym_blob_of(const QymShape& body);

/// A box as it is handed out; empty for a void one. Defined in `questions.cpp`; told of each solid of a file read as
/// well.
QymBoundsOut qym_bounds_of(const Bnd_Box& box);

/// How the faces of a shape are given triangles: within `deflection` of the faces and `angle` between the normals of
/// neighbours, a face left without any tried on its own, at `fallback` too where that is the coarser; whether the shape
/// carries its triangles, and only the faces without any are laid; whether the faces are laid on the pool.
struct QymLayStep {
    double deflection;
    double angle;
    double fallback;
    QymTrianglesHeld held;
    QymParallel parallel;
};

/// THE TRIANGLES OF A SHAPE LAID INTO ITS FACES, the one way a body is drawn. The stop of `cx` is heard at the steps of
/// the mesher and at every face tried on its own; a face no step meshes is left without triangles. Defined in
/// `mesh.cpp`; also read by `recognised_drawn.cpp`, which looks at the drawing a recognised body will have.
void qym_lay_triangles(const QymContext& cx, const TopoDS_Shape& shape, const QymLayStep& step);

/// What a mesh is made into.
enum class QymMeshUse {
    /// A body: solids of the closed pieces, a run of sides of one line along the border between the same two faces
    /// joined into one edge.
    Body,
    /// A patch of a recognised body: sheets, every side of the border kept an edge of its own, to meet the sides of
    /// the faces beside the patch.
    Patch,
};

/// The shells of a triangle mesh, faces built with their edges shared and neighbours on one plane one face; null
/// where this way does not come through; `dropped` counts the triangles with no area. The stop of `cx` is heard within
/// every loop over the mesh. Defined in `mesh_body.cpp`; also read by `recognised.cpp` for regions left as mesh.
TopoDS_Shape qym_mesh_shells(const QymContext& cx, const std::vector<gp_Pnt>& corners,
                             const std::vector<QymTriangle>& triangles, QymMeshUse use, size_t& dropped);

class BRepBuilderAPI_Sewing;

/// What was added to `sew` sewn, the stop of `cx` heard at the steps of the sewing: a stopped one throws. Defined in
/// `mesh_body.cpp`; also read by `recognised.cpp`.
void qym_perform_sewing(const QymContext& cx, BRepBuilderAPI_Sewing& sew);
