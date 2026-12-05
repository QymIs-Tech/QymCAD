// AN IGES FILE READ: its tree of subfigures and instances, or its groups read flat, or its solids where it holds no
// tree, the surfaces that close sewn into solids, each face in the colour of the surface it came from. The one job
// owned here: the reading of IGES; the tree it lays is `exchange_tree.hpp`'s, STEP `exchange.cpp`'s.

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

namespace qym_exchange {

/// 0.01 mm: the gap a writer's tolerance leaves between neighbouring surfaces of an IGES file, far below any feature.
constexpr double QYM_IGES_SEWING = 1.0e-2;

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
void qym_iges_face_colours(IGESControl_Reader& reader, const occ::handle<IGESData_IGESEntity>& e,
                           const TopoDS_Shape& solid, QymTreeNode& node) {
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
void qym_iges_walk(IGESControl_Reader& reader, const occ::handle<IGESBasic_SingularSubfigure>& inst, QymOptIndex parent,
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
    for (size_t one = 0; one < own.size(); ++one) {
        QymTreeNode piece;
        piece.parent = qym_index(at);
        piece.name = node.name + " " + std::to_string(one + 1);
        tree.solids.push_back(own[one].solid);
        piece.solid = qym_index(tree.solids.size() - 1);
        piece.colour = qym_solid_colour(own[one].entity);
        qym_iges_face_colours(reader, own[one].entity, own[one].solid, piece);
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
    const std::function<QymOptIndex(const occ::handle<IGESBasic_Group>&)> node_of =
        [&](const occ::handle<IGESBasic_Group>& g) {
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

}  // namespace qym_exchange
