// AN EXACT FILE READ FROM ITS BYTES INTO ITS TREE AND SOLIDS: STEP through XCAF, with product names, the tree, colours
// of parts and faces, repeated products; IGES, read from the path of a file holding the bytes, with subfigures, flat
// groups and loose surfaces sewn. Names are decoded in `exchange_names.cpp`, trees written in `exchange_write.cpp`. One
// file at a time: readers share OCCT's state.
//
// Reported behaviour: a print head from STEP came in as a flat list "Condor 1 ... 47" - no subassemblies, no names, no
// colours - where another program laid it out as its author built it. The plain reader flattened the file into one
// shape and dropped the product names, the tree and the styles on the way in; everything was in the file (80 products,
// 110 occurrences, 16 colours on that head).

#include "exchange.hpp"
#include "exchange_tree.hpp"

#include <BRepLib.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <IGESBasic_Group.hxx>
#include <IGESBasic_SingularSubfigure.hxx>
#include <IGESBasic_SubfigureDef.hxx>
#include <IGESControl_Reader.hxx>
#include <IGESData_IGESEntity.hxx>
#include <IGESData_IGESModel.hxx>
#include <IGESGraph_Color.hxx>
#include <IGESSolid_Face.hxx>
#include <IGESSolid_ManifoldSolid.hxx>
#include <IGESSolid_Shell.hxx>
#include <IFSelect_ReturnStatus.hxx>
#include <Interface_InterfaceModel.hxx>
#include <Interface_Static.hxx>
#include <Quantity_Color.hxx>
#include <STEPCAFControl_Reader.hxx>
#include <STEPControl_Reader.hxx>
#include <ShapeFix_Solid.hxx>
#include <TCollection_AsciiString.hxx>
#include <TCollection_HAsciiString.hxx>
#include <TDF_Label.hxx>
#include <NCollection_Sequence.hxx>
#include <TDF_Tool.hxx>
#include <TDocStd_Document.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Solid.hxx>
#include <TransferBRep.hxx>
#include <Transfer_TransientProcess.hxx>
#include <XCAFApp_Application.hxx>
#include <XCAFDoc_ColorTool.hxx>
#include <XCAFDoc_DocumentTool.hxx>
#include <XCAFDoc_ShapeTool.hxx>
#include <XSControl_TransferReader.hxx>
#include <XSControl_WorkSession.hxx>
#include <gp_GTrsf.hxx>

#include <algorithm>
#include <istream>
#include <map>
#include <streambuf>
#include <NCollection_IndexedMap.hxx>
#include <NCollection_Map.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

/// An exact file read: the tree as rows, the face colours, and the solids, whose bytes the import owns.
struct QymImport {
    std::vector<std::string> names;
    std::vector<QymImportNodeRow> nodes;
    std::vector<QymReadFaceColourRow> face_colours;
    std::vector<qym_exchange::QymReadSolid> owned;
    std::vector<QymReadSolidRow> solids;
};

namespace qym_exchange {

/// Two colours this close (the sum of the channels' differences, 0..1 each) are one colour.
constexpr double QYM_SAME_COLOUR = 1.0e-3;

/// THE BYTES OF A STEP FILE AS A STREAM, read where they lie, never copied.
class QymByteStream : public std::streambuf {
public:
    QymByteStream(const uint8_t* data, size_t len) {
        char* first = const_cast<char*>(reinterpret_cast<const char*>(data));
        setg(first, first, first + len);
    }

protected:
    pos_type seekoff(off_type off, std::ios_base::seekdir dir, std::ios_base::openmode) override {
        char* at = dir == std::ios_base::beg ? eback() : dir == std::ios_base::cur ? gptr() : egptr();
        return seek_to(at - eback() + off);
    }
    pos_type seekpos(pos_type pos, std::ios_base::openmode) override { return seek_to(off_type(pos)); }

private:
    pos_type seek_to(off_type place) {
        if (place < 0 || place > egptr() - eback()) return pos_type(off_type(-1));
        setg(eback(), eback() + place, egptr());
        return pos_type(place);
    }
};

/// Whether two colours are one, within `QYM_SAME_COLOUR`.
bool qym_same_colour(const QymSrgb& a, const QymSrgb& b) {
    return std::abs(a.r - b.r) + std::abs(a.g - b.g) + std::abs(a.b - b.b) <= QYM_SAME_COLOUR;
}

/// The colour most of `seen` have; none when `seen` is empty.
std::optional<QymSrgb> qym_most(const std::vector<QymSrgb>& seen) {
    std::optional<QymSrgb> best;
    size_t most = 0;
    for (const QymSrgb& c : seen) {
        const size_t n = static_cast<size_t>(
            std::count_if(seen.begin(), seen.end(), [&](const QymSrgb& o) { return qym_same_colour(c, o); }));
        if (n > most) {
            most = n;
            best = c;
        }
    }
    return best;
}

/// The place `i`, present.
QymOptIndex qym_index(size_t i) { return QymOptIndex{QymHas::Present, static_cast<uint32_t>(i)}; }

// --- STEP ------------------------------------------------------------------------------------------------------------

QymSrgb qym_srgb(const Quantity_Color& c) {
    double r = 0.0, g = 0.0, b = 0.0;
    c.Values(r, g, b, Quantity_TOC_sRGB);
    return QymSrgb{r, g, b};
}

std::optional<QymSrgb> qym_colour_of(const occ::handle<XCAFDoc_ColorTool> & ct, const TDF_Label& l) {
    Quantity_Color c;
    if (l.IsNull()) return std::nullopt;
    if (ct->GetColor(l, XCAFDoc_ColorSurf, c) || ct->GetColor(l, XCAFDoc_ColorGen, c)) return qym_srgb(c);
    return std::nullopt;
}

/// The colours the file gives the pieces of one product - its solids and faces - by the piece.
using QymPieceColours = QymShapeMap<QymSrgb>;

/// THE COLOURS OF THE PIECES OF `product`, read once off the labels under it: a colour asked by a shape goes over the
/// labels of every product of the file, and an engine of 39159 faces took some 5 s of it.
QymPieceColours qym_piece_colours(const occ::handle<XCAFDoc_ColorTool>& ct, const TDF_Label& product) {
    QymPieceColours colours;
    NCollection_Sequence<TDF_Label> pieces;
    XCAFDoc_ShapeTool::GetSubShapes(product, pieces);
    pieces.Append(product);
    for (int i = 1; i <= pieces.Length(); ++i) {
        const TopoDS_Shape piece = XCAFDoc_ShapeTool::GetShape(pieces.Value(i));
        if (piece.IsNull()) continue;
        if (const std::optional<QymSrgb> c = qym_colour_of(ct, pieces.Value(i))) colours.Bind(piece, *c);
    }
    return colours;
}

/// The colour of one piece of a product; none where the file gives it none.
std::optional<QymSrgb> qym_colour_of(const QymPieceColours& colours, const TopoDS_Shape& piece) {
    const QymSrgb* given = colours.Seek(piece);
    return given != nullptr ? std::optional<QymSrgb>(*given) : std::nullopt;
}

/// The colours the file gives single faces of `solid`, by the place of the face in its unique-face order.
void qym_step_face_colours(const QymPieceColours& colours, const TopoDS_Shape& solid,
                           std::vector<QymFaceColour>& out) {
    QymShapeSet seen;
    uint32_t place = 0;
    for (TopExp_Explorer ex(solid, TopAbs_FACE); ex.More(); ex.Next()) {
        if (!seen.Add(ex.Current())) continue;
        if (const std::optional<QymSrgb> c = qym_colour_of(colours, ex.Current()))
            out.push_back(QymFaceColour{place, *c});
        ++place;
    }
}

/// A PRODUCT MET BEFORE IS NOT READ AGAIN: the file holds it once and places it several times; its occurrence repeats
/// the body of the first one, so the document can bring it in as a clone of the same part rather than as a copy. The
/// repeat names the NODE of the first occurrence, as the tree is read (`ImportNode::repeat_of`). Reported behaviour:
/// it named the place of the solid among the solids - 0 for the first, the place of the file's own top node - so the
/// import found no solid there and the second plate of a file never came in.
void qym_repeat_solid(QymTree& tree, size_t was, size_t at) {
    tree.nodes[at].repeat_of = qym_index(was);
    if (!tree.nodes[at].colour) tree.nodes[at].colour = tree.nodes[was].colour;
}

/// A part of several bodies met before: every body of its first occurrence, in order, a repeat of its own under `at`,
/// naming the node of that body.
void qym_repeat_pieces(QymTree& tree, size_t was, size_t at) {
    const size_t count = tree.nodes.size();
    for (size_t j = 0; j < count; ++j) {
        const QymTreeNode& first = tree.nodes[j];
        if (first.parent.state != QymHas::Present || first.parent.index != was) continue;
        if (first.solid.state != QymHas::Present) continue;
        QymTreeNode piece = first;
        piece.parent = qym_index(at);
        piece.repeat_of = qym_index(j);
        piece.solid = QymOptIndex{QymHas::Absent, 0};
        tree.nodes.push_back(piece);
    }
}

/// What the walk of the tree of a STEP file works with.
struct QymStepWalk {
    /// The call whose stop the walk hears at every node.
    const QymContext& cx;
    /// The colours of the document.
    occ::handle<XCAFDoc_ColorTool> ct;
    /// The tree laid.
    QymTree& tree;
    /// The node of each product's first occurrence, by its label.
    std::map<std::string, size_t> first;
};

/// A body stays in the coordinates of its own product and the tree places it: a body baked into the world where it
/// stands could not be moved or mated as a part.
void qym_step_walk(QymStepWalk& walk, const TDF_Label& label, QymOptIndex parent) {
    qym_hear(walk.cx);
    const occ::handle<XCAFDoc_ColorTool>& ct = walk.ct;
    QymTree& tree = walk.tree;
    TDF_Label product = label;
    TopLoc_Location loc;
    if (XCAFDoc_ShapeTool::IsReference(label)) {
        XCAFDoc_ShapeTool::GetReferredShape(label, product);
        loc = XCAFDoc_ShapeTool::GetLocation(label);
    }
    QymTreeNode node;
    node.parent = parent;
    node.name = qym_step_name(product);
    if (node.name.empty()) node.name = qym_step_name(label);
    node.place = qym_placement_of(loc.Transformation());
    node.colour = qym_colour_of(ct, label);
    if (!node.colour) node.colour = qym_colour_of(ct, product);
    const size_t at = tree.nodes.size();
    tree.nodes.push_back(node);
    if (XCAFDoc_ShapeTool::IsAssembly(product)) {
        NCollection_Sequence<TDF_Label> parts;
        XCAFDoc_ShapeTool::GetComponents(product, parts);
        for (int i = 1; i <= parts.Length(); ++i)
            qym_step_walk(walk, parts.Value(i), qym_index(at));
        return;
    }
    TCollection_AsciiString entry;
    TDF_Tool::Entry(product, entry);
    const auto seen = walk.first.find(entry.ToCString());
    if (seen != walk.first.end()) {
        if (tree.nodes[seen->second].solid.state == QymHas::Present)
            qym_repeat_solid(tree, seen->second, at);
        else
            qym_repeat_pieces(tree, seen->second, at);
        return;
    }
    walk.first[entry.ToCString()] = at;
    const TopoDS_Shape shape = XCAFDoc_ShapeTool::GetShape(product);
    std::vector<TopoDS_Shape> own;
    for (TopExp_Explorer ex(shape, TopAbs_SOLID); ex.More(); ex.Next()) own.push_back(ex.Current());
    if (own.empty() && !shape.IsNull()) own.push_back(shape);
    const QymPieceColours colours = qym_piece_colours(ct, product);
    if (own.size() == 1) {
        tree.solids.push_back(own[0]);
        tree.nodes[at].solid = qym_index(tree.solids.size() - 1);
        if (!tree.nodes[at].colour) tree.nodes[at].colour = qym_colour_of(colours, own[0]);
        qym_step_face_colours(colours, own[0], tree.nodes[at].faces);
        return;
    }
    // a part of several bodies: each its own node under the part, numbered
    for (size_t k = 0; k < own.size(); ++k) {
        QymTreeNode piece;
        piece.parent = qym_index(at);
        piece.name = node.name + " " + std::to_string(k + 1);
        tree.solids.push_back(own[k]);
        piece.solid = qym_index(tree.solids.size() - 1);
        piece.colour = qym_colour_of(colours, own[k]);
        if (!piece.colour) piece.colour = node.colour;
        qym_step_face_colours(colours, own[k], piece.faces);
        tree.nodes.push_back(piece);
    }
}

/// The shape fixing a STEP file is read with by default, which the reader keeps to itself.
struct QymStepDefaults : STEPControl_Reader {
    DE_ShapeFixParameters defaults() const { return GetDefaultShapeFixParameters(); }
};

/// A reader of STEP let go of: the entities of its model side by side on the pool (`ClearEntities`), then the rest of
/// it. A read stopped halfway ends here, and one thread takes 1.5 s over an engine of 39159 faces.
void qym_let_go(STEPCAFControl_Reader* reader) noexcept {
    const QymStatus told = qym_guarded("exchange/read/let go", [&]() -> QymStatus {
        const occ::handle<Interface_InterfaceModel> model = reader->ChangeReader().Model();
        if (!model.IsNull()) model->ClearEntities();
        return qym_ok();
    });
    (void)told;  // what is not cleared here goes with the reader
    delete reader;
}

/// THE TREE OF A STEP FILE, walked from its free shapes; the read status of the file, `RetDone` when it read. The stop
/// of the call is heard inside the reading of the text and of its records, at every solid, face and healing of the
/// transfer, and at every node of the walk: nothing of the file is kept then.
///
/// A SHELL LEFT OPEN STAYS THE SOLID THE FILE CALLS IT: the reader's default fixing makes the open shell of a solid a
/// loose shell, which passes the door as a sheet with nothing said (the block of a file with one face taken out of its
/// closed shell). Read as the solid it is, it fails the check of the door, lands as it came and the refusal is said,
/// and the person mends it with faces and patches.
IFSelect_ReturnStatus qym_step_tree(const QymContext& cx, const QymSlice<uint8_t>& bytes, QymTree& tree) {
    Interface_Static::SetCVal("xstep.cascade.unit", "MM");
    occ::handle<XCAFApp_Application> app = XCAFApp_Application::GetApplication();
    occ::handle<TDocStd_Document> doc;
    app->NewDocument("MDTV-XCAF", doc);
    const std::shared_ptr<STEPCAFControl_Reader> held(new STEPCAFControl_Reader, qym_let_go);
    STEPCAFControl_Reader& reader = *held;
    reader.SetNameMode(true);
    reader.SetColorMode(true);
    // what the program keeps nothing of is not read: the tolerances drawn, the materials, the saved views, the
    // checks of volume and the metadata took 4 of the 12 s an engine of 254 solids was brought over in
    reader.SetLayerMode(false);
    reader.SetPropsMode(false);
    reader.SetMetaMode(false);
    reader.SetGDTMode(false);
    reader.SetMatMode(false);
    reader.SetViewMode(false);
    QymByteStream buffer(bytes.ptr, bytes.len);
    std::istream in(&buffer);
    IFSelect_ReturnStatus read = IFSelect_RetVoid;
    // the document is closed whatever the reading and the transfer throw, a stop heard included, then the throw goes on
    // to be told
    try {
        const occ::handle<QymProgress> heard = new QymProgress(cx.stop);
        Message_ProgressScope steps(heard->Start(), nullptr, 2);
        read = reader.ReadStream("file.step", in, steps.Next());
        qym_hear(cx);
        // the fixing is set after the read: set before it, the reader dropped it (its map stood empty after the call)
        DE_ShapeFixParameters fixing = QymStepDefaults{}.defaults();
        fixing.CreateOpenSolidMode = DE_ShapeFixParameters::FixMode::Fix;
        reader.SetShapeFixParameters(fixing);
        const bool transferred = read == IFSelect_RetDone && reader.Transfer(doc, steps.Next());
        qym_hear(cx);
        if (transferred) {
            NCollection_Sequence<TDF_Label> roots;
            XCAFDoc_DocumentTool::ShapeTool(doc->Main())->GetFreeShapes(roots);
            QymStepWalk walk{cx, XCAFDoc_DocumentTool::ColorTool(doc->Main()), tree, {}};
            for (int i = 1; i <= roots.Length(); ++i)
                qym_step_walk(walk, roots.Value(i), QymOptIndex{QymHas::Absent, 0});
        }
    } catch (...) {
        app->Close(doc);
        throw;
    }
    app->Close(doc);
    tree.reader = held;
    return read;
}

/// A shape read with no tree: a node at the top for each of its solids, or for the whole shape when it holds none.
void qym_flat_tree(const TopoDS_Shape& shape, QymTree& tree) {
    for (TopExp_Explorer ex(shape, TopAbs_SOLID); ex.More(); ex.Next()) tree.solids.push_back(ex.Current());
    if (tree.solids.empty()) tree.solids.push_back(shape);
    for (size_t k = 0; k < tree.solids.size(); ++k) {
        QymTreeNode node;
        node.solid = qym_index(k);
        tree.nodes.push_back(node);
    }
}

std::optional<QymRgb> qym_rgb(const std::optional<QymSrgb>& c) {
    if (!c) return std::nullopt;
    // in single precision, as the released program took a channel (its bridge handed f32 to the rounding): a file's
    // 0.0999999999 is byte 26 there, 25 in double (25.4999); 0.8999999982 is 230, 229 in double
    const auto channel = [](double v) {
        const float f = std::min(1.0F, std::max(0.0F, static_cast<float>(v)));
        return static_cast<uint8_t>(std::lroundf(f * 255.0F));
    };
    return QymRgb{channel(c->r), channel(c->g), channel(c->b)};
}

/// The tree as the rows of an import and its solids made ready, their bytes owned by it.
std::unique_ptr<QymImport> qym_import_of(const QymContext& cx, QymTree& tree) {
    auto made = std::make_unique<QymImport>();
    made->names.reserve(tree.nodes.size());
    for (const QymTreeNode& n : tree.nodes) made->names.push_back(n.name);
    made->owned = qym_read_solids(cx, tree.solids, std::move(tree.reader));
    made->solids.reserve(made->owned.size());
    for (const QymReadSolid& solid : made->owned)
        made->solids.push_back(QymReadSolidRow{qym_slice_of(solid.blob), solid.box, solid.faces});
    for (size_t i = 0; i < tree.nodes.size(); ++i) {
        const QymTreeNode& n = tree.nodes[i];
        const std::string& name = made->names[i];
        QymImportNodeRow row;
        std::memset(&row, 0, sizeof row);
        row.name =
            name.empty() ? QymOptStr{QymHas::Absent, QymStr{nullptr, 0}} : QymOptStr{QymHas::Present, qym_str_of(name)};
        row.parent = n.parent;
        row.place = n.place;
        row.solid = n.solid;
        const std::optional<QymRgb> rgb = qym_rgb(n.colour);
        row.colour = rgb ? QymOptRgb{QymHas::Present, *rgb} : QymOptRgb{QymHas::Absent, QymRgb{0, 0, 0}};
        row.repeat_of = n.repeat_of;
        row.face_colours_first = static_cast<uint32_t>(made->face_colours.size());
        for (const QymFaceColour& fc : n.faces)
            if (const std::optional<QymRgb> c = qym_rgb(fc.colour))
                made->face_colours.push_back(QymReadFaceColourRow{fc.face, *c});
        row.face_colours_count = static_cast<uint32_t>(made->face_colours.size()) - row.face_colours_first;
        made->nodes.push_back(row);
    }
    return made;
}

}  // namespace qym_exchange

using namespace qym_exchange;

extern "C" {

QymStatus qym_exchange_read(const QymContext* cx, const QymReadAsk* ask, QymImport** out) noexcept {
    return qym_guarded("exchange/read", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("exchange/read", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        *out = nullptr;
        if (!qym_slice_ok(ask->bytes)) return qym_fault("exchange/read", "null list of bytes");
        if (ask->path.len != 0 && ask->path.ptr == nullptr) return qym_fault("exchange/read", "null path");
        const std::string path = ask->path.len == 0 ? std::string() : std::string(ask->path.ptr, ask->path.len);
        return qym_locked(QymShared::Exchange, [&]() -> QymStatus {
            // another read held the readers till now
            qym_hear(*cx);
            QymTree tree;
            IFSelect_ReturnStatus read = IFSelect_RetVoid;
            switch (ask->format) {
                case QymFormat::Step: read = qym_step_tree(*cx, ask->bytes, tree); break;
                case QymFormat::Iges:
                    if (path.empty())
                        return qym_fault("exchange/read", "an IGES file is read from a path, and none was given");
                    read = qym_iges_tree(path, tree);
                    qym_hear(*cx);
                    if (read == IFSelect_RetDone && tree.solids.empty()) {
                        tree = QymTree();
                        qym_flat_tree(qym_iges_shape(path), tree);
                        if (tree.solids.size() == 1 && tree.solids[0].IsNull()) tree = QymTree();
                    }
                    break;
                default: return qym_fault("exchange/read", "a format of no known code");
            }
            if (read != IFSelect_RetDone)
                return qym_refuse(QymReason::FileNotReadable, "exchange/read",
                                  "the reader of the format refused the bytes");
            if (tree.solids.empty())
                return qym_refuse(QymReason::FileNothingInside, "exchange/read", "the file holds no shape");
            return qym_hand_out(qym_import_of(*cx, tree), out, "exchange/read");
        });
    });
}

QymStatus qym_import_view(const QymImport* import, QymImportView* view) noexcept {
    return qym_guarded("exchange/import/view", [&]() -> QymStatus {
        const QymStatus need = qym_need("exchange/import/view", {{"null import", import}, {"null view", view}});
        if (!qym_is_ok(need)) return need;
        *view = QymImportView{qym_slice_of(import->nodes), qym_slice_of(import->face_colours),
                              qym_slice_of(import->solids)};
        return qym_ok();
    });
}

QymStatus qym_import_free(QymImport* import) noexcept {
    return qym_guarded("exchange/import/free", [&]() -> QymStatus {
        const QymStatus need = qym_need("exchange/import/free", {{"null import", import}});
        if (!qym_is_ok(need)) return need;
        delete import;
        return qym_ok();
    });
}

}  // extern "C"
