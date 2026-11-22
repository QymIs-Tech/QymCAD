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

/// An exact file read: the tree as rows, the face colours, and the solids, which the import owns.
struct QymImport {
    std::vector<std::string> names;
    std::vector<QymImportNodeRow> nodes;
    std::vector<QymReadFaceColourRow> face_colours;
    std::vector<std::unique_ptr<QymShape>> owned;
    std::vector<const QymShape*> solids;
};

namespace {

/// A colour in sRGB, each channel 0..1, as the files give it.
struct QymSrgb {
    double r;
    double g;
    double b;
};

/// The colour of one face of a read solid, by its place in the unique-face order of the solid.
struct QymFaceColour {
    uint32_t face;
    QymSrgb colour;
};

/// One node of a tree as the file builds it: an occurrence or a part, its name, where it stands in its parent, the
/// solid it holds or repeats, its colour and the colours of single faces of its solid.
struct QymTreeNode {
    std::string name;
    QymOptIndex parent{QymHas::Absent, 0};
    QymPlacement place{QymVec3{1, 0, 0}, QymVec3{0, 1, 0}, QymVec3{0, 0, 1}, QymVec3{0, 0, 0}};
    QymOptIndex solid{QymHas::Absent, 0};
    QymOptIndex repeat_of{QymHas::Absent, 0};
    std::optional<QymSrgb> colour;
    std::vector<QymFaceColour> faces;
};

/// A tree read and its solids, in the order the tree meets them.
struct QymTree {
    std::vector<QymTreeNode> nodes;
    std::vector<TopoDS_Shape> solids;
};

/// 0.01 mm: the gap a writer's tolerance leaves between neighbouring surfaces of an IGES file, far below any feature.
constexpr double QYM_IGES_SEWING = 1.0e-2;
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

std::optional<QymSrgb> qym_colour_of(const occ::handle<XCAFDoc_ColorTool> & ct, const TopoDS_Shape& s) {
    Quantity_Color c;
    if (ct->GetColor(s, XCAFDoc_ColorSurf, c) || ct->GetColor(s, XCAFDoc_ColorGen, c)) return qym_srgb(c);
    return std::nullopt;
}

/// The colours the file gives single faces of `solid`, by the place of the face in its unique-face order.
void qym_step_face_colours(const occ::handle<XCAFDoc_ColorTool> & ct, const TopoDS_Shape& solid,
                           std::vector<QymFaceColour>& out) {
    QymShapeSet seen;
    uint32_t place = 0;
    for (TopExp_Explorer ex(solid, TopAbs_FACE); ex.More(); ex.Next()) {
        if (!seen.Add(ex.Current())) continue;
        if (const std::optional<QymSrgb> c = qym_colour_of(ct, ex.Current())) out.push_back(QymFaceColour{place, *c});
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

/// A body stays in the coordinates of its own product and the tree places it: a body baked into the world where it
/// stands could not be moved or mated as a part.
void qym_step_walk(const occ::handle<XCAFDoc_ColorTool> & ct, const TDF_Label& label, QymOptIndex parent, QymTree& tree,
                   std::map<std::string, size_t>& first) {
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
            qym_step_walk(ct, parts.Value(i), qym_index(at), tree, first);
        return;
    }
    TCollection_AsciiString entry;
    TDF_Tool::Entry(product, entry);
    const auto seen = first.find(entry.ToCString());
    if (seen != first.end()) {
        if (tree.nodes[seen->second].solid.state == QymHas::Present)
            qym_repeat_solid(tree, seen->second, at);
        else
            qym_repeat_pieces(tree, seen->second, at);
        return;
    }
    first[entry.ToCString()] = at;
    const TopoDS_Shape shape = XCAFDoc_ShapeTool::GetShape(product);
    std::vector<TopoDS_Shape> own;
    for (TopExp_Explorer ex(shape, TopAbs_SOLID); ex.More(); ex.Next()) own.push_back(ex.Current());
    if (own.empty() && !shape.IsNull()) own.push_back(shape);
    if (own.size() == 1) {
        tree.solids.push_back(own[0]);
        tree.nodes[at].solid = qym_index(tree.solids.size() - 1);
        if (!tree.nodes[at].colour) tree.nodes[at].colour = qym_colour_of(ct, own[0]);
        qym_step_face_colours(ct, own[0], tree.nodes[at].faces);
        return;
    }
    // a part of several bodies: each its own node under the part, numbered
    for (size_t k = 0; k < own.size(); ++k) {
        QymTreeNode piece;
        piece.parent = qym_index(at);
        piece.name = node.name + " " + std::to_string(k + 1);
        tree.solids.push_back(own[k]);
        piece.solid = qym_index(tree.solids.size() - 1);
        piece.colour = qym_colour_of(ct, own[k]);
        if (!piece.colour) piece.colour = node.colour;
        qym_step_face_colours(ct, own[k], piece.faces);
        tree.nodes.push_back(piece);
    }
}

/// The shape fixing a STEP file is read with by default, which the reader keeps to itself.
struct QymStepDefaults : STEPControl_Reader {
    DE_ShapeFixParameters defaults() const { return GetDefaultShapeFixParameters(); }
};

/// THE TREE OF A STEP FILE, walked from its free shapes; the read status of the file, `RetDone` when it read.
///
/// A SHELL LEFT OPEN STAYS THE SOLID THE FILE CALLS IT: the reader's default fixing makes the open shell of a solid a
/// loose shell, which passes the door as a sheet with nothing said (the block of a file with one face taken out of its
/// closed shell). Read as the solid it is, it fails the check of the door, lands as it came and the refusal is said,
/// and the person mends it with faces and patches.
IFSelect_ReturnStatus qym_step_tree(const QymSlice<uint8_t>& bytes, QymTree& tree) {
    Interface_Static::SetCVal("xstep.cascade.unit", "MM");
    occ::handle<XCAFApp_Application> app = XCAFApp_Application::GetApplication();
    occ::handle<TDocStd_Document> doc;
    app->NewDocument("MDTV-XCAF", doc);
    STEPCAFControl_Reader reader;
    reader.SetNameMode(true);
    reader.SetColorMode(true);
    reader.SetLayerMode(false);
    QymByteStream buffer(bytes.ptr, bytes.len);
    std::istream in(&buffer);
    const IFSelect_ReturnStatus read = reader.ReadStream("file.step", in);
    // the fixing is set after the read: set before it, the reader dropped it (its map stood empty after the call)
    DE_ShapeFixParameters fixing = QymStepDefaults{}.defaults();
    fixing.CreateOpenSolidMode = DE_ShapeFixParameters::FixMode::Fix;
    reader.SetShapeFixParameters(fixing);
    // the document is closed whatever the transfer throws, then the throw goes on to be told
    try {
        if (read == IFSelect_RetDone && reader.Transfer(doc)) {
            const occ::handle<XCAFDoc_ColorTool> ct = XCAFDoc_DocumentTool::ColorTool(doc->Main());
            NCollection_Sequence<TDF_Label> roots;
            XCAFDoc_DocumentTool::ShapeTool(doc->Main())->GetFreeShapes(roots);
            std::map<std::string, size_t> first;  // the node of each product's first occurrence, by its label
            for (int i = 1; i <= roots.Length(); ++i)
                qym_step_walk(ct, roots.Value(i), QymOptIndex{QymHas::Absent, 0}, tree, first);
        }
    } catch (...) {
        app->Close(doc);
        throw;
    }
    app->Close(doc);
    return read;
}

// --- IGES ------------------------------------------------------------------------------------------------------------

/// The colour an IGES entity is drawn in: a colour entity (314, its components in per cent) or one of the eight
/// numbered colours of the standard.
std::optional<QymSrgb> qym_iges_colour(const occ::handle<IGESData_IGESEntity> & e) {
    if (e.IsNull()) return std::nullopt;
    if (e->DefColor() == IGESData_DefReference) {
        const occ::handle<IGESGraph_Color> c = occ::down_cast<IGESGraph_Color>(e->Color());
        if (c.IsNull()) return std::nullopt;
        double r = 0.0, g = 0.0, b = 0.0;
        c->RGBIntensity(r, g, b);
        return QymSrgb{r / 100.0, g / 100.0, b / 100.0};
    }
    static const QymSrgb numbered[8] = {{0, 0, 0}, {1, 0, 0}, {0, 1, 0}, {0, 0, 1},
                                        {1, 1, 0}, {1, 0, 1}, {0, 1, 1}, {1, 1, 1}};
    const int n = e->DefColor() == IGESData_DefValue ? e->RankColor() : 0;
    if (n < 1 || n > 8) return std::nullopt;
    return numbered[n - 1];
}

/// The colour of a solid: its own, or the one most of its faces have. Files colour faces only, and a face of another
/// colour - a thread, a label - is a face of a colour of its own, not a reason to leave the whole part without one.
std::optional<QymSrgb> qym_solid_colour(const occ::handle<IGESData_IGESEntity> & e) {
    if (const std::optional<QymSrgb> own = qym_iges_colour(e)) return own;
    const occ::handle<IGESSolid_ManifoldSolid> m = occ::down_cast<IGESSolid_ManifoldSolid>(e);
    if (m.IsNull() || m->Shell().IsNull()) return std::nullopt;
    std::vector<QymSrgb> seen;
    for (int i = 1; i <= m->Shell()->NbFaces(); ++i)
        if (const std::optional<QymSrgb> c = qym_iges_colour(m->Shell()->Face(i))) seen.push_back(*c);
    return qym_most(seen);
}

/// The faces of `solid` whose colour in the file differs from the body's (every coloured face when the body has none),
/// by the place of the face in the solid's unique-face order. A face of the file is found in the body through what the
/// reading made of it.
void qym_iges_face_colours(IGESControl_Reader& reader, const occ::handle<IGESData_IGESEntity> & e, const TopoDS_Shape& solid,
                           QymTreeNode& node) {
    const occ::handle<IGESSolid_ManifoldSolid> m = occ::down_cast<IGESSolid_ManifoldSolid>(e);
    if (m.IsNull() || m->Shell().IsNull()) return;
    QymShapeIndex places;
    TopExp::MapShapes(solid, TopAbs_FACE, places);
    const occ::handle<Transfer_TransientProcess> & tp = reader.WS()->TransferReader()->TransientProcess();
    for (int i = 1; i <= m->Shell()->NbFaces(); ++i) {
        const std::optional<QymSrgb> c = qym_iges_colour(m->Shell()->Face(i));
        if (!c || (node.colour && qym_same_colour(*c, *node.colour))) continue;
        const TopoDS_Shape f = TransferBRep::ShapeResult(tp, m->Shell()->Face(i));
        const int place = f.IsNull() ? 0 : places.FindIndex(f);
        if (place >= 1) node.faces.push_back(QymFaceColour{static_cast<uint32_t>(place - 1), *c});
    }
}

/// The closed shells of `sewn` made solids, the open ones left shells; a lone face sews into no shell and stays itself.
std::vector<TopoDS_Shape> qym_pieces_of(const TopoDS_Shape& sewn) {
    std::vector<TopoDS_Shape> pieces;
    for (TopExp_Explorer ex(sewn, TopAbs_SHELL); ex.More(); ex.Next()) {
        const TopoDS_Shell& sh = TopoDS::Shell(ex.Current());
        TopoDS_Shape piece = sh;
        if (BRep_Tool::IsClosed(sh)) {
            ShapeFix_Solid fix;
            const TopoDS_Solid solid = fix.SolidFromShell(sh);
            if (!solid.IsNull()) piece = solid;
        }
        pieces.push_back(piece);
    }
    if (pieces.empty()) pieces.push_back(sewn);
    return pieces;
}

/// SURFACES SEWN INTO THE BODIES THEY CLOSE, each face in the colour of the surface it came from: sewing gives a face
/// anew, and its history says which surface it was. Each body is a node under `parent`, named `name` (numbered when the
/// set sews into several), its colour the one most of its faces have, and the faces of another colour faces of a colour
/// of their own.
void qym_iges_sewn(IGESControl_Reader& reader, const std::vector<occ::handle<IGESData_IGESEntity>>& members,
                   QymOptIndex parent, const std::string& name, QymTree& tree) {
    BRepBuilderAPI_Sewing sew(QYM_IGES_SEWING, true, true, true);
    struct Painted {
        TopoDS_Shape face;
        QymSrgb colour;
    };
    std::vector<Painted> painted;
    for (const occ::handle<IGESData_IGESEntity> & e : members) {
        const std::optional<QymSrgb> c = qym_iges_colour(e);
        const int before = reader.NbShapes();
        reader.TransferEntity(e);
        for (int k = before + 1; k <= reader.NbShapes(); ++k)
            for (TopExp_Explorer ex(reader.Shape(k), TopAbs_FACE); ex.More(); ex.Next()) {
                sew.Add(ex.Current());
                if (c) painted.push_back(Painted{ex.Current(), *c});
            }
    }
    sew.Perform();
    const TopoDS_Shape sewn = sew.SewedShape();
    if (sewn.IsNull()) return;
    QymShapeMap<QymSrgb> colour_of;
    for (const Painted& p : painted) {
        const TopoDS_Shape now = sew.IsModified(p.face) ? sew.Modified(p.face) : p.face;
        colour_of.UnBind(now);
        colour_of.Bind(now, p.colour);
    }
    const std::vector<TopoDS_Shape> pieces = qym_pieces_of(sewn);
    for (size_t k = 0; k < pieces.size(); ++k) {
        QymTreeNode node;
        node.parent = parent;
        node.name = pieces.size() == 1 || name.empty() ? name : name + " " + std::to_string(k + 1);
        QymShapeIndex places;
        TopExp::MapShapes(pieces[k], TopAbs_FACE, places);
        std::vector<QymFaceColour> coloured;
        for (int i = 1; i <= places.Extent(); ++i)
            if (const QymSrgb* c = colour_of.Seek(places(i)))
                coloured.push_back(QymFaceColour{static_cast<uint32_t>(i - 1), *c});
        std::vector<QymSrgb> seen;
        for (const QymFaceColour& fc : coloured) seen.push_back(fc.colour);
        node.colour = qym_most(seen);
        for (const QymFaceColour& fc : coloured)
            if (!qym_same_colour(fc.colour, *node.colour)) node.faces.push_back(fc);
        tree.solids.push_back(pieces[k]);
        node.solid = qym_index(tree.solids.size() - 1);
        tree.nodes.push_back(node);
    }
}

/// The solids an entity transfers into, each with the entity it came from.
struct QymOwnSolid {
    TopoDS_Shape solid;
    occ::handle<IGESData_IGESEntity> entity;
};

void qym_transfer_solids(IGESControl_Reader& reader, const occ::handle<IGESData_IGESEntity> & e,
                         std::vector<QymOwnSolid>& own) {
    const int before = reader.NbShapes();
    reader.TransferEntity(e);
    for (int k = before + 1; k <= reader.NbShapes(); ++k)
        for (TopExp_Explorer ex(reader.Shape(k), TopAbs_SOLID); ex.More(); ex.Next())
            own.push_back(QymOwnSolid{ex.Current(), e});
}

/// One instance of a subfigure (408) and what its definition (308) holds. A definition met before is not read again
/// when it holds bodies: its instance repeats the first one's, as a repeated STEP product does; one that holds
/// instances is walked again, so the parts under it come as repeats themselves.
void qym_iges_walk(IGESControl_Reader& reader, const occ::handle<IGESBasic_SingularSubfigure> & inst, QymOptIndex parent,
                   QymTree& tree, std::map<const Standard_Transient*, size_t>& first) {
    const occ::handle<IGESBasic_SubfigureDef> def = inst->Subfigure();
    QymTreeNode node;
    node.parent = parent;
    // THE PRODUCT'S NAME IS ON ITS DEFINITION. The name property of an instance (406) names the assembly it stands in:
    // in the print head of a report all eight instances at the top carry the name of the head and their definitions
    // the names of the eight subassemblies. It stands in only when the definition has none.
    node.name = def.IsNull() ? std::string() : qym_iges_name(def->Name());
    if (node.name.empty() && inst->HasName()) node.name = qym_iges_name(inst->NameValue());
    // the placement: the instance's translation and scale, then its own transformation matrix. Not through a rigid
    // transform: a matrix written with rounding is not exactly orthogonal, and OCCT refuses such a one as a rigid
    // transform with an exception that ended the whole reading.
    const double k = inst->HasScaleFactor() ? inst->ScaleFactor() : 1.0;
    const gp_XYZ tr = inst->Translation();
    gp_GTrsf place;
    place.SetValue(1, 1, k);
    place.SetValue(2, 2, k);
    place.SetValue(3, 3, k);
    place.SetTranslationPart(tr);
    if (inst->HasTransf()) place.PreMultiply(inst->CompoundLocation());
    node.place = QymPlacement{QymVec3{place.Value(1, 1), place.Value(2, 1), place.Value(3, 1)},
                              QymVec3{place.Value(1, 2), place.Value(2, 2), place.Value(3, 2)},
                              QymVec3{place.Value(1, 3), place.Value(2, 3), place.Value(3, 3)},
                              QymVec3{place.Value(1, 4), place.Value(2, 4), place.Value(3, 4)}};
    node.colour = qym_iges_colour(inst);
    const size_t at = tree.nodes.size();
    tree.nodes.push_back(node);
    if (def.IsNull()) return;
    std::vector<occ::handle<IGESData_IGESEntity>> bodies;
    std::vector<occ::handle<IGESBasic_SingularSubfigure>> inner;
    for (int i = 1; i <= def->NbEntities(); ++i) {
        const occ::handle<IGESData_IGESEntity> e = def->AssociatedEntity(i);
        if (e.IsNull()) continue;
        const occ::handle<IGESBasic_SingularSubfigure> sub = occ::down_cast<IGESBasic_SingularSubfigure>(e);
        if (!sub.IsNull())
            inner.push_back(sub);
        else if (e->TypeNumber() == 186 || e->TypeNumber() == 514)
            bodies.push_back(e);
    }
    for (const occ::handle<IGESBasic_SingularSubfigure> & sub : inner)
        qym_iges_walk(reader, sub, qym_index(at), tree, first);
    if (bodies.empty()) return;
    const auto seen = first.find(def.get());
    if (seen != first.end()) {
        if (tree.nodes[seen->second].solid.state == QymHas::Present && inner.empty())
            qym_repeat_solid(tree, seen->second, at);
        else
            qym_repeat_pieces(tree, seen->second, at);
        return;
    }
    first[def.get()] = at;
    // every body in the definition's own coordinates: an entity transferred by itself carries only its own
    // transformation, not the instance's
    std::vector<QymOwnSolid> own;
    for (const occ::handle<IGESData_IGESEntity> & e : bodies) qym_transfer_solids(reader, e, own);
    if (own.size() == 1 && inner.empty()) {
        tree.solids.push_back(own[0].solid);
        QymTreeNode& here = tree.nodes[at];
        here.solid = qym_index(tree.solids.size() - 1);
        if (!here.colour) here.colour = qym_solid_colour(own[0].entity);
        qym_iges_face_colours(reader, own[0].entity, own[0].solid, here);
        return;
    }
    for (size_t k = 0; k < own.size(); ++k) {
        QymTreeNode piece;
        piece.parent = qym_index(at);
        piece.name = node.name + " " + std::to_string(k + 1);
        tree.solids.push_back(own[k].solid);
        piece.solid = qym_index(tree.solids.size() - 1);
        piece.colour = qym_solid_colour(own[k].entity);
        qym_iges_face_colours(reader, own[k].entity, own[k].solid, piece);
        tree.nodes.push_back(piece);
    }
}

/// Surfaces and open shells standing on their own: sewn by the group that lists them.
bool qym_iges_loose(const occ::handle<IGESData_IGESEntity> & e) {
    static const int loose_types[] = {514, 144, 143, 128, 108, 114, 118, 120,
                                                   122, 140, 190, 192, 194, 196, 198};
    return !e.IsNull() &&
           std::find(std::begin(loose_types), std::end(loose_types), e->TypeNumber()) != std::end(loose_types);
}

/// A FLAT IGES FILE: no subfigure instances, but solids (186) standing on their own, as a program that writes no
/// subfigures lays an assembly out. Every solid is a node, under its name property, in its colours; a group (402) is a
/// subassembly holding what it lists, a group listed in another stands under it. A member of a group is logically
/// dependent on it (status 2) and still a body of its own; only a physically dependent entity (1, 3) is a part of
/// another. Surfaces and open shells (514) standing on their own are sewn by the group that lists them.
bool qym_iges_flat(IGESControl_Reader& reader, const occ::handle<IGESData_IGESModel> & model, QymTree& tree) {
    std::vector<occ::handle<IGESData_IGESEntity>> bodies;
    std::vector<occ::handle<IGESData_IGESEntity>> loose;
    std::vector<occ::handle<IGESBasic_Group>> groups;
    for (int i = 1; i <= model->NbEntities(); ++i) {
        const occ::handle<IGESData_IGESEntity> e = model->Entity(i);
        const int dep = e->SubordinateStatus();
        if (dep == 1 || dep == 3 || e->BlankStatus() != 0) continue;
        if (qym_iges_loose(e)) {
            loose.push_back(e);
            continue;
        }
        if (e->TypeNumber() == 186) bodies.push_back(e);
        const occ::handle<IGESBasic_Group> g = occ::down_cast<IGESBasic_Group>(e);
        if (!g.IsNull()) groups.push_back(g);
    }
    if (bodies.empty() && loose.empty()) return false;
    // the group each body and each group stands in: the first that lists it
    std::map<const Standard_Transient*, occ::handle<IGESBasic_Group>> within;
    for (const occ::handle<IGESBasic_Group> & g : groups)
        for (int k = 1; k <= g->NbEntities(); ++k) {
            const occ::handle<IGESData_IGESEntity> m = g->Entity(k);
            if (!m.IsNull() && within.count(m.get()) == 0) within[m.get()] = g;
        }
    // a group's node, made when the first body under it is met; a group listing itself does not go round
    std::map<const Standard_Transient*, QymOptIndex> made;
    const std::function<QymOptIndex(const occ::handle<IGESBasic_Group> &)> node_of = [&](const occ::handle<IGESBasic_Group> & g) {
        const auto was = made.find(g.get());
        if (was != made.end()) return was->second;
        made[g.get()] = QymOptIndex{QymHas::Absent, 0};
        const auto up = within.find(g.get());
        QymTreeNode node;
        node.parent = up == within.end() ? QymOptIndex{QymHas::Absent, 0} : node_of(up->second);
        node.name = qym_iges_own_name(g);
        node.colour = qym_iges_colour(g);
        tree.nodes.push_back(node);
        return made[g.get()] = qym_index(tree.nodes.size() - 1);
    };
    const auto parent_of = [&](const occ::handle<IGESData_IGESEntity> & e) {
        const auto up = within.find(e.get());
        return up == within.end() ? QymOptIndex{QymHas::Absent, 0} : node_of(up->second);
    };
    for (const occ::handle<IGESData_IGESEntity> & e : bodies) {
        const QymOptIndex parent = parent_of(e);
        const std::string name = qym_iges_own_name(e);
        std::vector<QymOwnSolid> own;
        qym_transfer_solids(reader, e, own);
        for (size_t k = 0; k < own.size(); ++k) {
            QymTreeNode node;
            node.parent = parent;
            node.name = own.size() == 1 || name.empty() ? name : name + " " + std::to_string(k + 1);
            tree.solids.push_back(own[k].solid);
            node.solid = qym_index(tree.solids.size() - 1);
            node.colour = qym_solid_colour(e);
            qym_iges_face_colours(reader, e, own[k].solid, node);
            tree.nodes.push_back(node);
        }
    }
    // THE SURFACES, BY THE GROUP THAT LISTS THEM: a group of surfaces alone is a part, its bodies standing where it
    // stands; a group listing other things too is a subassembly holding them. Loose surfaces are sewn together.
    struct LooseSet {
        occ::handle<IGESBasic_Group> group;
        std::vector<occ::handle<IGESData_IGESEntity>> members;
    };
    std::vector<LooseSet> sets;
    for (const occ::handle<IGESData_IGESEntity> & e : loose) {
        const auto up = within.find(e.get());
        const occ::handle<IGESBasic_Group> g = up == within.end() ? occ::handle<IGESBasic_Group>() : up->second;
        auto set = std::find_if(sets.begin(), sets.end(), [&](const LooseSet& s) { return s.group == g; });
        if (set == sets.end()) set = sets.insert(sets.end(), LooseSet{g, {}});
        set->members.push_back(e);
    }
    for (const LooseSet& set : sets) {
        QymOptIndex parent{QymHas::Absent, 0};
        std::string name;
        if (!set.group.IsNull()) {
            name = qym_iges_own_name(set.group);
            bool surfaces_alone = true;
            for (int k = 1; k <= set.group->NbEntities() && surfaces_alone; ++k)
                surfaces_alone = qym_iges_loose(set.group->Entity(k));
            parent = surfaces_alone ? parent_of(set.group) : node_of(set.group);
        }
        qym_iges_sewn(reader, set.members, parent, name, tree);
    }
    return !tree.solids.empty();
}

/// AN IGES FILE IS READ FROM ITS PATH, by a reader made for it, in millimetres whatever unit the file was written in.
/// The reader of IGES in OCCT 7.9.3 takes no stream: its work library does not implement `ReadStream`, which then
/// fails on every file. The Rust side writes the bytes into a file of the program's own scratch folder for the read
/// and deletes it on every way out (`crate::exchange`).
IFSelect_ReturnStatus qym_iges_read(const std::string& path, IGESControl_Reader& reader) {
    if (path.empty()) return IFSelect_RetError;
    Interface_Static::SetCVal("xstep.cascade.unit", "MM");
    return reader.ReadFile(path.c_str());
}

/// THE TREE OF AN IGES FILE THAT HOLDS ONE: subfigure definitions (308) are the products, their singular instances
/// (408) the occurrences. Measured on the print head of a report: 79 definitions, 110 instances, 70 solids - the tree
/// its STEP holds. A file with no instance standing on its own is read flat.
IFSelect_ReturnStatus qym_iges_tree(const std::string& path, QymTree& tree) {
    IGESControl_Reader reader;
    const IFSelect_ReturnStatus read = qym_iges_read(path, reader);
    if (read != IFSelect_RetDone) return read;
    const occ::handle<IGESData_IGESModel> model = occ::down_cast<IGESData_IGESModel>(reader.Model());
    if (model.IsNull()) return IFSelect_RetVoid;
    std::vector<occ::handle<IGESBasic_SingularSubfigure>> tops;
    for (int i = 1; i <= model->NbEntities(); ++i) {
        const occ::handle<IGESData_IGESEntity> e = model->Entity(i);
        if (e->TypeNumber() == 408 && e->SubordinateStatus() == 0 && e->BlankStatus() == 0)
            tops.push_back(occ::down_cast<IGESBasic_SingularSubfigure>(e));
    }
    if (tops.empty()) {
        qym_iges_flat(reader, model, tree);
        return read;
    }
    std::map<const Standard_Transient*, size_t> first;
    for (const occ::handle<IGESBasic_SingularSubfigure> & t : tops)
        if (!t.IsNull()) qym_iges_walk(reader, t, QymOptIndex{QymHas::Absent, 0}, tree, first);
    return read;
}

/// AN IGES FILE READ AS SOLIDS WHERE IT CAN BE, where it holds no tree. IGES mostly carries trimmed surfaces rather
/// than solids (entity 144; the solid entity 186 is an optional part of the standard): they are sewn into shells, and a
/// shell that closes becomes a solid; one that stays open comes back as the sewn shell, so an open surface model is
/// still shown rather than refused. WHAT STANDS ON ITS OWN IS TAKEN DIRECTLY when the file has solids or shells:
/// measured on a 145 MB assembly, its roots were four groups (402, form 7), and reading through them ran past thirty
/// minutes on one core; its 217 independent solids (186) read directly in 55 s. What only describes others - a group, a
/// property, a transform, a colour - draws nothing on its own and is left to the entities that use it.
TopoDS_Shape qym_iges_shape(const std::string& path) {
    IGESControl_Reader reader;
    if (qym_iges_read(path, reader) != IFSelect_RetDone) return TopoDS_Shape();
    const occ::handle<IGESData_IGESModel> model = occ::down_cast<IGESData_IGESModel>(reader.Model());
    bool has_bodies = false;
    for (int i = 1; !model.IsNull() && i <= model->NbEntities() && !has_bodies; ++i) {
        const occ::handle<IGESData_IGESEntity> e = model->Entity(i);
        has_bodies =
            (e->TypeNumber() == 186 || e->TypeNumber() == 514) && e->SubordinateStatus() == 0 && e->BlankStatus() == 0;
    }
    if (has_bodies) {
        for (int i = 1; i <= model->NbEntities(); ++i) {
            const occ::handle<IGESData_IGESEntity> e = model->Entity(i);
            const int t = e->TypeNumber();
            const bool describes_others = t == 402 || t == 406 || t == 124 || t == 314 || t == 312;
            if (e->SubordinateStatus() == 0 && e->BlankStatus() == 0 && !describes_others) reader.TransferEntity(e);
        }
    } else {
        reader.TransferRoots();
    }
    const TopoDS_Shape shape = reader.OneShape();
    if (shape.IsNull() || TopExp_Explorer(shape, TopAbs_SOLID).More()) return shape;
    BRepBuilderAPI_Sewing sew(QYM_IGES_SEWING, true, true, true);
    for (TopExp_Explorer ex(shape, TopAbs_FACE); ex.More(); ex.Next()) sew.Add(ex.Current());
    sew.Perform();
    const TopoDS_Shape sewn = sew.SewedShape();
    if (sewn.IsNull()) return shape;
    TopoDS_Compound out;
    BRep_Builder b;
    b.MakeCompound(out);
    bool any = false;
    for (TopExp_Explorer ex(sewn, TopAbs_SHELL); ex.More(); ex.Next()) {
        for (const TopoDS_Shape& piece : qym_pieces_of(ex.Current())) b.Add(out, piece);
        any = true;
    }
    return any ? TopoDS_Shape(out) : sewn;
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

/// The tree as the rows of an import, its solids labelled Positional and owned by it.
std::unique_ptr<QymImport> qym_import_of(QymTree& tree) {
    auto made = std::make_unique<QymImport>();
    made->names.reserve(tree.nodes.size());
    for (const QymTreeNode& n : tree.nodes) made->names.push_back(n.name);
    for (const TopoDS_Shape& s : tree.solids) {
        std::unique_ptr<QymShape> solid = qym_born(s);
        if (!solid) throw Standard_Failure("a solid read is empty");
        made->solids.push_back(solid.get());
        made->owned.push_back(std::move(solid));
    }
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

}  // namespace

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
            QymTree tree;
            IFSelect_ReturnStatus read = IFSelect_RetVoid;
            switch (ask->format) {
                case QymFormat::Step: read = qym_step_tree(ask->bytes, tree); break;
                case QymFormat::Iges:
                    if (path.empty())
                        return qym_fault("exchange/read", "an IGES file is read from a path, and none was given");
                    read = qym_iges_tree(path, tree);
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
            return qym_hand_out(qym_import_of(tree), out, "exchange/read");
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
