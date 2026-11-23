// THE ONE BLOB VERSION: a held shape into bytes and back, its exact geometry and the label of every face and edge.
//
// Reported behaviour: making a cut meant waiting a couple of minutes for a rebuild. The first operation after opening a
// file rebuilt the whole timeline: the bundle held meshes and faces while not one body had a live B-rep, so the kernel
// built everything anew. The solid itself goes into the file.
//
// LABELS DO NOT GO INTO A BREP STREAM: they live beside the shape, keyed by its elements, and the stream knows nothing
// of them. So they are written out beside it, by the place of each element in the unique-element order of the shape:
// the walk is deterministic and survives a write-read round trip, so the labels land where they were. If they did not,
// fillets and chamfers would land on the wrong edges - the worst possible defect.
//
// Little-endian, written field by field (never a copy of a record's memory):
//   "QYMB" | version u32 = 2 | length of the shape stream u64 | the stream (`BinTools`, no triangulation) |
//   face rows | edge rows | beside rows, each list a count u32 then rows of the element's place u32 and a label
//   (kind, role, index, piece, source as u32, name as u64) | the sum u64 (FNV-1a) of every byte before it.
//
// THE SUM IS CHECKED BEFORE THE STREAM IS READ: `BinTools` handed a damaged stream does not always refuse it - one of
// forty seeded damages of a saved block (a stretch of the stream repeated) held the reader for minutes in a loop over
// counts read from the damage. Damaged bytes are refused by the sum and never reach it.
// What is remembered of a shape (volumes, validity, box, fresh faces) is not stored; neither are the split and absorbed
// records, which are cleared before a shape lands.
//
// THE BLOB OF THE RELEASED KERNEL is read here too (`qym_blob_read_released`), so this file is the one owner of the
// bytes a body is kept as. The released kernel wrote (little-endian u32 fields) `"QYMB" | version (2 or 3) | faces nf |
// edges ne | face descriptors [nf] | split-of [nf] | split index [nf] | edge descriptors [ne] | (version 3) the face
// beside each free edge [ne] | the shape stream (BinTools, no triangulation)`, every descriptor the name of the element
// in the table of the document, 0 for none. The places are those of `TopExp::MapShapes` over the shape, faces and
// edges each from 1 - the order the blob of this kernel keys its labels by, over the same stream. Every descriptor
// becomes the `Named` label of the name of this build it translates to, the order of the name written beside it as
// the naming writes it beside every name it gives (the merge rule, `qym_label_wins`): a face carried from the released
// shape keeps the face of the earlier node in a merge, as it did in the released program; with no order written it
// lost every merge to a name of a known order. A descriptor with no translation leaves its element without a label;
// a blob whose counts are not those of its shape hands out no name at all, as the released kernel held it. The split
// records are not carried: this kernel clears them before a shape lands. Its version number shares the magic of this
// kernel's blob, so which reader reads the bytes is the caller's to say, never guessed from them.

#include "common.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <BinTools.hxx>
#include <TopExp.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopExp_Explorer.hxx>
#include <BRep_Builder.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Iterator.hxx>
#include <TopoDS_Solid.hxx>
#include <TopoDS.hxx>

#include <algorithm>
#include <cstring>
#include <sstream>
#include <unordered_map>
#include "collections.hpp"

namespace {

constexpr uint8_t QYM_BLOB_MAGIC[4] = {'Q', 'Y', 'M', 'B'};
constexpr uint32_t QYM_BLOB_VERSION = 2;
/// The FNV-1a 64-bit offset basis and prime the sum of a blob is made by.
constexpr uint64_t QYM_SUM_OFFSET = 0xcbf29ce484222325ULL;
constexpr uint64_t QYM_SUM_PRIME = 0x00000100000001b3ULL;

/// The sum of `len` bytes from `data`.
uint64_t qym_sum(const uint8_t* data, size_t len) {
    uint64_t h = QYM_SUM_OFFSET;
    for (size_t k = 0; k < len; ++k) h = (h ^ data[k]) * QYM_SUM_PRIME;
    return h;
}

/// Bytes written little-endian, one field after another.
struct QymBlobWriter {
    std::vector<uint8_t> bytes;

    void u32(uint32_t v) {
        for (int k = 0; k < 4; ++k) bytes.push_back(static_cast<uint8_t>((v >> (8 * k)) & 0xFFU));
    }
    void u64(uint64_t v) {
        for (int k = 0; k < 8; ++k) bytes.push_back(static_cast<uint8_t>((v >> (8 * k)) & 0xFFU));
    }
    void label(uint32_t place, const QymLabel& l) {
        u32(place);
        u32(static_cast<uint32_t>(l.kind));
        u32(static_cast<uint32_t>(l.role));
        u32(l.index);
        u32(l.piece);
        u32(static_cast<uint32_t>(l.source));
        u64(l.name.bits);
    }
    /// The rows of the labels of the elements in `order`: a count, then a row per labelled element.
    void rows(const QymShapeIndex& order, const QymLabels& labels) {
        uint32_t count = 0;
        for (int i = 1; i <= order.Extent(); ++i)
            if (labels.IsBound(order(i))) ++count;
        u32(count);
        for (int i = 1; i <= order.Extent(); ++i)
            if (const QymLabel* l = labels.Seek(order(i))) label(static_cast<uint32_t>(i - 1), *l);
    }
};

/// Bytes read little-endian; every read says whether the bytes held it.
struct QymBlobReader {
    const uint8_t* data;
    size_t len;
    size_t at = 0;

    bool u32(uint32_t& v) {
        if (len - at < 4) return false;
        v = 0;
        for (int k = 0; k < 4; ++k) v |= static_cast<uint32_t>(data[at + static_cast<size_t>(k)]) << (8 * k);
        at += 4;
        return true;
    }
    bool u64(uint64_t& v) {
        if (len - at < 8) return false;
        v = 0;
        for (int k = 0; k < 8; ++k) v |= static_cast<uint64_t>(data[at + static_cast<size_t>(k)]) << (8 * k);
        at += 8;
        return true;
    }
    /// A label as written, or false when it is cut short or names a kind, role or source of no known code.
    bool label(QymLabel& out) {
        uint32_t kind = 0, role = 0, index = 0, piece = 0, source = 0;
        uint64_t name = 0;
        if (!u32(kind) || !u32(role) || !u32(index) || !u32(piece) || !u32(source) || !u64(name)) return false;
        switch (kind) {
            case static_cast<uint32_t>(QymLabelKind::Positional): out = qym_positional(index); return true;
            case static_cast<uint32_t>(QymLabelKind::Named):
                out = qym_named(QymName{name});
                out.index = index;
                out.piece = piece;
                return true;
            case static_cast<uint32_t>(QymLabelKind::Role): break;
            default: return false;
        }
        const bool role_known =
            role >= static_cast<uint32_t>(QymFaceRole::CapStart) && role <= static_cast<uint32_t>(QymFaceRole::Placed);
        const bool source_known = source >= static_cast<uint32_t>(QymLabelSource::Recipe) &&
                                  source <= static_cast<uint32_t>(QymLabelSource::Name);
        if (!role_known || !source_known) return false;
        out = qym_role(static_cast<QymFaceRole>(role), index, piece);
        out.source = static_cast<QymLabelSource>(source);
        out.name = QymName{name};
        return true;
    }
    /// The rows of one list onto the elements of `order`; false when a row is cut short or its place is past them.
    bool rows(const QymShapeIndex& order, QymLabels& labels) {
        uint32_t count = 0;
        if (!u32(count)) return false;
        for (uint32_t k = 0; k < count; ++k) {
            uint32_t place = 0;
            QymLabel l = qym_label_zero();
            if (!u32(place) || !label(l)) return false;
            if (place >= static_cast<uint32_t>(order.Extent())) return false;
            labels.Bind(order(static_cast<int>(place) + 1), l);
        }
        return true;
    }
};

/// How many points a face is sampled at along each of its parameters, and an edge along its curve.
constexpr int QYM_STATE_FACE_STEPS = 5;
constexpr int QYM_STATE_EDGE_STEPS = 5;

/// A coordinate into a state row, 0 and -0 written alike.
void qym_state_number(QymBlobWriter& w, double v) {
    const double same = v == 0.0 ? 0.0 : v;
    uint64_t bits = 0;
    std::memcpy(&bits, &same, sizeof bits);
    w.u64(bits);
}

/// A point into a state row.
void qym_state_point(QymBlobWriter& w, const gp_Pnt& p) {
    qym_state_number(w, p.X());
    qym_state_number(w, p.Y());
    qym_state_number(w, p.Z());
}

/// The label of `element` in `labels` into a state row, by the fields a blob carries of its kind
/// (`QymBlobReader::label` keeps no more): a body loaded from its blob states as the body it was written from. A zero
/// for no label.
void qym_state_label(QymBlobWriter& w, const QymLabels& labels, const TopoDS_Shape& element) {
    const QymLabel* l = labels.Seek(element);
    if (!l) {
        w.u32(0);
        return;
    }
    w.u32(static_cast<uint32_t>(l->kind) + 1U);
    switch (l->kind) {
        case QymLabelKind::Positional: w.u32(l->index); return;
        case QymLabelKind::Named:
            w.u64(l->name.bits);
            w.u32(l->index);
            w.u32(l->piece);
            return;
        case QymLabelKind::Role: w.label(0, *l); return;
    }
    w.label(0, *l);
}

/// The rows of a list sorted and written after their count: the state does not depend on their order.
void qym_state_rows(QymBlobWriter& out, std::vector<std::vector<uint8_t>>& rows) {
    std::sort(rows.begin(), rows.end());
    out.u64(static_cast<uint64_t>(rows.size()));
    for (const std::vector<uint8_t>& row : rows) out.bytes.insert(out.bytes.end(), row.begin(), row.end());
}

QymStatus qym_unreadable(const char* what) { return qym_refuse(QymReason::ShapeBytesUnreadable, "blob/read", what); }

/// The step every refusal of a released blob is told under.
constexpr const char* QYM_RELEASED_STEP = "blob/released";

QymStatus qym_released_unreadable(const char* what) {
    return qym_refuse(QymReason::ShapeBytesUnreadable, QYM_RELEASED_STEP, what);
}

/// The descriptors the released kernel wrote beside the faces or the edges of a body, in the order of its elements.
using QymDescriptors = std::vector<uint32_t>;

/// `count` descriptors read on; false when the bytes end before them.
bool qym_descriptors(QymBlobReader& r, uint32_t count, QymDescriptors& out) {
    if (count > (r.len - r.at) / 4) return false;
    out.resize(count);
    for (uint32_t& d : out)
        if (!r.u32(d)) return false;
    return true;
}

/// The descriptors of one list laid onto the elements of `order`, place by place, as the labels of the names they
/// translate to; a descriptor with no translation leaves its element without a label. The list is as long as `order`
/// or shorter (a version 2 blob has no face beside an edge).
void qym_released_labels(const QymDescriptors& descriptors, const std::unordered_map<uint32_t, QymLabel>& names,
                         const QymShapeIndex& order, QymLabels& labels) {
    const size_t places = std::min(descriptors.size(), static_cast<size_t>(order.Extent()));
    for (size_t k = 0; k < places; ++k) {
        const auto name = names.find(descriptors[k]);
        if (name != names.end()) labels.Bind(order(static_cast<int>(k) + 1), name->second);
    }
}

/// A shape read from a blob and the order of its faces and edges: the places `TopExp::MapShapes` gives them, from 1,
/// the order both blobs key their labels by.
struct QymOrdered {
    TopoDS_Shape shape;
    QymShapeIndex faces;
    QymShapeIndex edges;
};

/// THE SHAPE OF A STREAM (`BinTools`, no triangulation) of `length` bytes at `data`, with the order of its faces and
/// edges, refused under `step` where the stream holds no shape: the one reading of the stream both blobs keep.
QymStatus qym_read_stream(const uint8_t* data, size_t length, const char* step, QymOrdered& out) {
    const std::string stream_step = std::string(step) + "/stream";
    const QymStatus read = qym_guarded(stream_step.c_str(), [&]() -> QymStatus {
        std::istringstream is(std::string(reinterpret_cast<const char*>(data), length), std::ios::binary);
        BinTools::Read(out.shape, is);
        return qym_ok();
    });
    if (!qym_is_ok(read)) {
        const std::string words(read.detail.text, read.detail.len);
        return qym_refuse(QymReason::ShapeBytesUnreadable, step, words.c_str());
    }
    if (out.shape.IsNull()) return qym_refuse(QymReason::ShapeBytesUnreadable, step, "the shape stream holds no shape");
    TopExp::MapShapes(out.shape, TopAbs_FACE, out.faces);
    TopExp::MapShapes(out.shape, TopAbs_EDGE, out.edges);
    return qym_ok();
}

/// The labels a blob hands out with its shape.
struct QymBlobLabels {
    QymLabels faces;
    QymLabels edges;
    QymLabels beside;
};

/// The shape of a blob handed out under `step` with its labels.
QymStatus qym_hand_out_labelled(const QymOrdered& ordered, const QymBlobLabels& labels, QymShape** out,
                                const char* step) {
    std::unique_ptr<QymShape> made = qym_born(ordered.shape, [&](QymShape& q, QymCounters&) {
        q.faces = labels.faces;
        q.edges = labels.edges;
    });
    if (made) made->beside = labels.beside;
    return qym_hand_out(std::move(made), out, step);
}

}  // namespace

extern "C" {

QymStatus qym_blob_write(const QymContext* cx, const QymShape* shape, QymRows** bytes) noexcept {
    return qym_guarded("blob/write", [&]() -> QymStatus {
        const QymStatus need = qym_need("blob/write", {{"null context", cx}, {"null rows", bytes}});
        if (!qym_is_ok(need)) return need;
        *bytes = nullptr;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "blob/write");
        // BINARY AND WITHOUT TRIANGULATION: on a real document the text format came to 7.4 MB of raw solids, and the
        // triangles are kept apart from the solid and drawn from there
        std::ostringstream os(std::ios::binary);
        BinTools::Write(shape->shape, os, false, false, BinTools_FormatVersion_CURRENT);
        const std::string stream = os.str();
        QymShapeIndex faces;
        QymShapeIndex edges;
        TopExp::MapShapes(shape->shape, TopAbs_FACE, faces);
        TopExp::MapShapes(shape->shape, TopAbs_EDGE, edges);
        QymBlobWriter w;
        w.bytes.reserve(16 + stream.size() + 36 * static_cast<size_t>(faces.Extent() + 2 * edges.Extent()));
        w.bytes.insert(w.bytes.end(), std::begin(QYM_BLOB_MAGIC), std::end(QYM_BLOB_MAGIC));
        w.u32(QYM_BLOB_VERSION);
        w.u64(static_cast<uint64_t>(stream.size()));
        w.bytes.insert(w.bytes.end(), stream.begin(), stream.end());
        w.rows(faces, shape->faces);
        w.rows(edges, shape->edges);
        w.rows(edges, shape->beside);
        w.u64(qym_sum(w.bytes.data(), w.bytes.size()));
        return qym_hand_out(qym_rows_of(std::move(w.bytes)), bytes, "blob/write");
    });
}

QymStatus qym_blob_read(const QymContext* cx, const QymBytesAsk* ask, QymShape** out) noexcept {
    return qym_guarded("blob/read", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("blob/read", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        if (!qym_slice_ok(ask->bytes)) return qym_fault("blob/read", "null list of bytes");
        QymBlobReader r{ask->bytes.ptr, ask->bytes.len};
        if (r.len < sizeof QYM_BLOB_MAGIC + 8 || std::memcmp(r.data, QYM_BLOB_MAGIC, sizeof QYM_BLOB_MAGIC) != 0)
            return qym_unreadable("the bytes are no blob of a shape");
        // the sum at the end, then everything before it read as the blob
        r.len -= 8;
        QymBlobReader tail{ask->bytes.ptr + r.len, 8};
        uint64_t sum = 0;
        if (!tail.u64(sum) || sum != qym_sum(r.data, r.len))
            return qym_unreadable("the bytes of the blob do not add up");
        r.at = sizeof QYM_BLOB_MAGIC;
        uint32_t version = 0;
        uint64_t length = 0;
        if (!r.u32(version)) return qym_unreadable("the blob ends before its version");
        // a foreign version is not guessed at
        if (version != QYM_BLOB_VERSION) return qym_unreadable("the blob is of another version");
        if (!r.u64(length) || length > r.len - r.at) return qym_unreadable("the shape stream runs past the end");
        QymOrdered ordered;
        const QymStatus read = qym_read_stream(r.data + r.at, static_cast<size_t>(length), "blob/read", ordered);
        if (!qym_is_ok(read)) return read;
        r.at += static_cast<size_t>(length);
        QymBlobLabels labels;
        // LABELS ARE NOT HANDED OUT BY A PLACE THE SHAPE DOES NOT HAVE: they would silently land in the wrong places,
        // so a row past the elements makes the whole blob unreadable rather than a body named wrongly
        if (!r.rows(ordered.faces, labels.faces) || !r.rows(ordered.edges, labels.edges) ||
            !r.rows(ordered.edges, labels.beside))
            return qym_unreadable("the labels run past the end of the blob or past the elements of the shape");
        if (r.at != r.len) return qym_unreadable("bytes stand past the end of the blob");
        return qym_hand_out_labelled(ordered, labels, out, "blob/read");
    });
}

QymStatus qym_blob_read_released(const QymContext* cx, const QymReleasedAsk* ask, QymShape** out) noexcept {
    return qym_guarded(QYM_RELEASED_STEP, [&]() -> QymStatus {
        const QymStatus need =
            qym_need(QYM_RELEASED_STEP, {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        if (!qym_slice_ok(ask->bytes) || !qym_slice_ok(ask->names))
            return qym_fault(QYM_RELEASED_STEP, "null list of bytes or of names");
        // a descriptor named twice takes the last name, as a table filled row by row does; a row is a Named label
        std::unordered_map<uint32_t, QymLabel> names;
        for (size_t k = 0; k < ask->names.len; ++k) {
            const QymReleasedRow& row = ask->names.ptr[k];
            if (row.label.kind != QymLabelKind::Named) return qym_fault(QYM_RELEASED_STEP, "a released name of no name");
            names[row.descriptor] = row.label;
        }
        QymBlobReader r{ask->bytes.ptr, ask->bytes.len};
        if (r.len < sizeof QYM_BLOB_MAGIC || std::memcmp(r.data, QYM_BLOB_MAGIC, sizeof QYM_BLOB_MAGIC) != 0)
            return qym_released_unreadable("the bytes are no blob of the released kernel");
        r.at = sizeof QYM_BLOB_MAGIC;
        uint32_t version = 0, nf = 0, ne = 0;
        if (!r.u32(version) || (version != 2 && version != 3))
            return qym_released_unreadable("the blob is of no released version");
        if (!r.u32(nf) || !r.u32(ne)) return qym_released_unreadable("the blob ends before its counts");
        QymDescriptors faces, split_of, split_index, edges, beside;
        if (!qym_descriptors(r, nf, faces) || !qym_descriptors(r, nf, split_of) ||
            !qym_descriptors(r, nf, split_index) || !qym_descriptors(r, ne, edges) ||
            (version == 3 && !qym_descriptors(r, ne, beside)))
            return qym_released_unreadable("the descriptors run past the end of the blob");
        QymOrdered ordered;
        const QymStatus read = qym_read_stream(r.data + r.at, r.len - r.at, QYM_RELEASED_STEP, ordered);
        if (!qym_is_ok(read)) return read;
        // A SOLID OF A RELEASED BLOB IS TURNED TO FACE OUT where it was stored inside out: the check of a body passes a
        // block whose shell faces in (sound, closed, -1000 mm^3), and an operation on it lands what its volume says
        // backward - a cut of a block of 10 from its corner left -1875, the volume of the union. The order of the faces
        // and edges stays: turning a shell changes no face, and the maps take a face whichever way it is turned.
        // the turn is the solid turned as a whole (the same solid, the other way): set in the place of the one read -
        // the shape itself, or a child of the compound it is
        const auto turned = [](const TopoDS_Shape& shape) {
            if (shape.ShapeType() != TopAbs_SOLID) return shape;
            TopoDS_Solid own = TopoDS::Solid(shape);
            qym_face_out(own);
            return TopoDS_Shape(own);
        };
        if (ordered.shape.ShapeType() == TopAbs_SOLID) {
            ordered.shape = turned(ordered.shape);
        } else if (ordered.shape.ShapeType() == TopAbs_COMPOUND) {
            BRep_Builder builder;
            TopoDS_Compound whole;
            builder.MakeCompound(whole);
            for (TopoDS_Iterator child(ordered.shape); child.More(); child.Next()) builder.Add(whole, turned(child.Value()));
            ordered.shape = whole;
        }
        QymBlobLabels labels;
        // THE COUNTS OF THE BLOB HAVE TO BE THOSE OF ITS SHAPE: where they differ, the order or the shape itself is
        // another, and names handed out by place would land on the wrong faces. The body is held without names, so its
        // references fail honestly rather than resolve wrongly, as the released kernel held it (`qym_shape_from_brep`)
        const bool counted = static_cast<uint32_t>(ordered.faces.Extent()) == nf &&
                             static_cast<uint32_t>(ordered.edges.Extent()) == ne;
        if (counted) {
            qym_released_labels(faces, names, ordered.faces, labels.faces);
            qym_released_labels(edges, names, ordered.edges, labels.edges);
            qym_released_labels(beside, names, ordered.edges, labels.beside);
        }
        return qym_hand_out_labelled(ordered, labels, out, QYM_RELEASED_STEP);
    });
}

QymStatus qym_blob_state(const QymContext* cx, const QymShape* shape, QymRows** bytes) noexcept {
    return qym_guarded("blob/state", [&]() -> QymStatus {
        const QymStatus need = qym_need("blob/state", {{"null context", cx}, {"null rows", bytes}});
        if (!qym_is_ok(need)) return need;
        *bytes = nullptr;
        if (!qym_alive(shape)) return qym_not_held(QymInput::Asked, "blob/state");
        QymShapeIndex solids, shells, faces, edges, vertices;
        TopExp::MapShapes(shape->shape, TopAbs_SOLID, solids);
        TopExp::MapShapes(shape->shape, TopAbs_SHELL, shells);
        TopExp::MapShapes(shape->shape, TopAbs_FACE, faces);
        TopExp::MapShapes(shape->shape, TopAbs_EDGE, edges);
        TopExp::MapShapes(shape->shape, TopAbs_VERTEX, vertices);
        std::vector<std::vector<uint8_t>> face_rows, edge_rows, vertex_rows;
        // a face: its label, its orientation, the kind of its surface and five by five points over its bounds
        for (int i = 1; i <= faces.Extent(); ++i) {
            const TopoDS_Face& f = TopoDS::Face(faces(i));
            QymBlobWriter w;
            qym_state_label(w, shape->faces, f);
            w.u32(static_cast<uint32_t>(f.Orientation()));
            double u0 = 0.0, u1 = 0.0, v0 = 0.0, v1 = 0.0;
            BRepTools::UVBounds(f, u0, u1, v0, v1);
            const BRepAdaptor_Surface surface(f, false);
            w.u32(static_cast<uint32_t>(surface.GetType()));
            const double last = QYM_STATE_FACE_STEPS - 1;
            for (int a = 0; a < QYM_STATE_FACE_STEPS; ++a)
                for (int b = 0; b < QYM_STATE_FACE_STEPS; ++b)
                    qym_state_point(w, surface.Value(u0 + (u1 - u0) * a / last, v0 + (v1 - v0) * b / last));
            face_rows.push_back(std::move(w.bytes));
        }
        // an edge: its label and the label of the face it stood beside, and five points along its curve
        for (int i = 1; i <= edges.Extent(); ++i) {
            const TopoDS_Edge& e = TopoDS::Edge(edges(i));
            QymBlobWriter w;
            qym_state_label(w, shape->edges, e);
            qym_state_label(w, shape->beside, e);
            const bool degenerated = BRep_Tool::Degenerated(e);
            w.u32(degenerated ? 1U : 0U);
            if (!degenerated) {
                const BRepAdaptor_Curve curve(e);
                const double first = curve.FirstParameter();
                const double span = curve.LastParameter() - first;
                const double last = QYM_STATE_EDGE_STEPS - 1;
                for (int a = 0; a < QYM_STATE_EDGE_STEPS; ++a) qym_state_point(w, curve.Value(first + span * a / last));
            }
            edge_rows.push_back(std::move(w.bytes));
        }
        for (int i = 1; i <= vertices.Extent(); ++i) {
            QymBlobWriter w;
            qym_state_point(w, BRep_Tool::Pnt(TopoDS::Vertex(vertices(i))));
            vertex_rows.push_back(std::move(w.bytes));
        }
        QymBlobWriter out;
        out.u64(static_cast<uint64_t>(solids.Extent()));
        out.u64(static_cast<uint64_t>(shells.Extent()));
        qym_state_rows(out, face_rows);
        qym_state_rows(out, edge_rows);
        qym_state_rows(out, vertex_rows);
        return qym_hand_out(qym_rows_of(std::move(out.bytes)), bytes, "blob/state");
    });
}

}  // extern "C"
