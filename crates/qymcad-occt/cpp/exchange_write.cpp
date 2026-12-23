// A TREE WRITTEN AS THE BYTES OF AN EXACT FILE. STEP as an assembly through the document machinery (XCAF): every node a
// product - a part with its body, its name and its colour, a subassembly with its name - and every node under a parent
// an occurrence of its product in its place; a node that repeats an earlier one places that one's product again, so the
// file holds a clone's product once. IGES flat: every body where the tree places it in the world, as trimmed surfaces,
// the kind every IGES reader handles. The bodies are only read; one file at a time (`QymShared::Exchange`).

#include "common.hpp"

#include <BRepBuilderAPI_Transform.hxx>
#include <optional>
#include <IFSelect_ReturnStatus.hxx>
#include <IGESControl_Controller.hxx>
#include <IGESControl_Writer.hxx>
#include <Interface_Static.hxx>
#include <Quantity_Color.hxx>
#include <STEPCAFControl_Writer.hxx>
#include <STEPControl_Controller.hxx>
#include <STEPControl_StepModelType.hxx>
#include <TCollection_ExtendedString.hxx>
#include <TDF_Label.hxx>
#include <TDataStd_Name.hxx>
#include <TDocStd_Document.hxx>
#include <TopLoc_Location.hxx>
#include <XCAFApp_Application.hxx>
#include <XCAFDoc_ColorTool.hxx>
#include <XCAFDoc_DocumentTool.hxx>
#include <XCAFDoc_ShapeTool.hxx>

#include <sstream>

namespace {

/// The nodes of a tree to write, checked: every body held, every place a transformation, every reference to another
/// node and to the face colours inside the request.
QymStatus qym_tree_holds(const QymWriteAsk& ask, std::vector<gp_Trsf>& places) {
    if (!qym_slice_ok(ask.nodes) || !qym_slice_ok(ask.face_colours))
        return qym_fault("exchange/write", "null list of nodes or face colours");
    for (const QymExportNodeRow& n : qym_items(ask.nodes)) {
        if (n.body.state == QymHas::Present && !qym_alive(n.body.shape))
            return qym_not_held(QymInput::Asked, "exchange/write");
        if (!qym_slice_ok(QymSlice<char>{n.name.ptr, n.name.len})) return qym_fault("exchange/write", "null name");
        if (static_cast<size_t>(n.face_colours_first) + n.face_colours_count > ask.face_colours.len)
            return qym_fault("exchange/write", "the face colours of a node run past the list");
        gp_Trsf t;
        if (!qym_trsf(n.place, t)) return qym_fault("exchange/write", "a placement spans no volume");
        places.push_back(t);
    }
    return qym_ok();
}

/// The node `i` refers to by `which`, when it is an earlier node.
bool qym_earlier(const QymOptIndex& which, size_t i) {
    return which.state == QymHas::Present && static_cast<size_t>(which.index) < i;
}

Quantity_Color qym_colour(const QymRgb& c) {
    return Quantity_Color(c.r / 255.0, c.g / 255.0, c.b / 255.0, Quantity_TOC_sRGB);
}

/// FACES OF A COLOUR OF THEIR OWN: found by their names in the live body, coloured as its sub-shapes.
/// `moved` is the copy the shape of a part at the top was written as, or null: a face of the body is coloured as the
/// face of the copy it became.
void qym_colour_faces(const QymWriteAsk& ask, const QymExportNodeRow& n, const occ::handle<XCAFDoc_ShapeTool> & st,
                      const occ::handle<XCAFDoc_ColorTool> & ct, const TDF_Label& product,
                      const BRepBuilderAPI_Transform* moved) {
    const QymShape& body = *n.body.shape;
    for (uint32_t k = 0; k < n.face_colours_count; ++k) {
        const QymWriteFaceColourRow& fc = ask.face_colours.ptr[n.face_colours_first + k];
        const QymByName by = qym_find_by_name(body, TopAbs_FACE, fc.face);
        if (by.found.empty()) continue;
        const TopoDS_Shape& face = by.found.front().element;
        const TDF_Label sub = st->AddSubShape(product, moved == nullptr ? face : moved->ModifiedShape(face));
        if (!sub.IsNull()) ct->SetColor(sub, qym_colour(fc.colour), XCAFDoc_ColorSurf);
    }
}

/// The tree as a STEP document written into `os`; whether the writer did its work.
bool qym_write_step(const QymWriteAsk& ask, const std::vector<gp_Trsf>& places, std::ostream& os) {
    // the statics of the STEP writer are defined by its controller: set before it, the unit is dropped and the first
    // file a process writes says millimetres, whatever was asked
    STEPControl_Controller::Init();
    Interface_Static::SetCVal("write.step.unit", ask.unit == QymLengthUnit::Inch ? "INCH" : "MM");
    occ::handle<XCAFApp_Application> app = XCAFApp_Application::GetApplication();
    occ::handle<TDocStd_Document> doc;
    app->NewDocument("MDTV-XCAF", doc);
    bool written = false;
    // the document is closed whatever the writer throws, then the throw goes on to be told
    try {
        const occ::handle<XCAFDoc_ShapeTool> st = XCAFDoc_DocumentTool::ShapeTool(doc->Main());
        const occ::handle<XCAFDoc_ColorTool> ct = XCAFDoc_DocumentTool::ColorTool(doc->Main());
        std::vector<TDF_Label> product(ask.nodes.len);
        std::vector<std::string> names;
        for (size_t i = 0; i < ask.nodes.len; ++i) {
            const QymExportNodeRow& n = ask.nodes.ptr[i];
            names.emplace_back(n.name.ptr == nullptr ? "" : std::string(n.name.ptr, n.name.len));
            if (qym_earlier(n.same_as, i)) {
                product[i] = product[n.same_as.index];
                continue;
            }
            if (n.body.state == QymHas::Present) {
                // a part at the top of the tree has no occurrence to carry its place, and a shape written with a
                // location is laid as an assembly of one occurrence, its name left on the assembly: the shape of a part
                // at the top is written moved to where it stands. Without it every part at the top came back at the
                // origin of the file: a block placed at x = 30 read back at x = 0.
                const bool top = !qym_earlier(n.parent, i) && places[i].Form() != gp_Identity;
                // the document knows a product by its shape, so a shape that stands under several nodes would give
                // them all the name and the colours of the last: a node after the first is written as a copy
                TDF_Label written_before;
                const bool again = st->FindShape(n.body.shape->shape, written_before);
                std::optional<BRepBuilderAPI_Transform> moved;
                if (top || again) moved.emplace(n.body.shape->shape, top ? places[i] : gp_Trsf(), true);
                product[i] = st->AddShape(moved ? moved->Shape() : n.body.shape->shape, false);
                if (n.colour.state == QymHas::Present)
                    ct->SetColor(product[i], qym_colour(n.colour.rgb), XCAFDoc_ColorSurf);
                qym_colour_faces(ask, n, st, ct, product[i], moved ? &*moved : nullptr);
            } else {
                product[i] = st->NewShape();
            }
            TDataStd_Name::Set(product[i], TCollection_ExtendedString(names[i].c_str(), true));
        }
        for (size_t i = 0; i < ask.nodes.len; ++i) {
            const QymExportNodeRow& n = ask.nodes.ptr[i];
            if (!qym_earlier(n.parent, i)) continue;
            const TDF_Label occurrence =
                st->AddComponent(product[n.parent.index], product[i], TopLoc_Location(places[i]));
            TDataStd_Name::Set(occurrence, TCollection_ExtendedString(names[i].c_str(), true));
        }
        st->UpdateAssemblies();
        STEPCAFControl_Writer writer;
        writer.SetNameMode(true);
        writer.SetColorMode(true);
        written = writer.Transfer(doc, STEPControl_AsIs) && writer.WriteStream(os) == IFSelect_RetDone;
    } catch (...) {
        app->Close(doc);
        throw;
    }
    app->Close(doc);
    return written;
}

/// The tree as an IGES file written into `os`, in the unit asked (the coordinates are converted, the model itself is in
/// millimetres); whether the writer did its work. A node that repeats another places that one's body again.
bool qym_write_iges(const QymWriteAsk& ask, const std::vector<gp_Trsf>& places, std::ostream& os) {
    IGESControl_Controller::Init();
    IGESControl_Writer writer(ask.unit == QymLengthUnit::Inch ? "IN" : "MM", 0);
    std::vector<gp_Trsf> world(ask.nodes.len);
    for (size_t i = 0; i < ask.nodes.len; ++i) {
        const QymExportNodeRow& n = ask.nodes.ptr[i];
        world[i] = qym_earlier(n.parent, i) ? world[n.parent.index].Multiplied(places[i]) : places[i];
        const QymOptShape* body = &n.body;
        if (body->state != QymHas::Present && qym_earlier(n.same_as, i)) body = &ask.nodes.ptr[n.same_as.index].body;
        if (body->state != QymHas::Present || body->shape->shape.IsNull()) continue;
        BRepBuilderAPI_Transform placed(body->shape->shape, world[i], true);
        if (!writer.AddShape(placed.Shape())) return false;
    }
    writer.ComputeModel();
    return writer.Write(os) != false;
}

}  // namespace

extern "C" {

QymStatus qym_exchange_write(const QymContext* cx, const QymWriteAsk* ask, QymRows** bytes) noexcept {
    return qym_guarded("exchange/write", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("exchange/write", {{"null context", cx}, {"null request", ask}, {"null rows", bytes}});
        if (!qym_is_ok(need)) return need;
        *bytes = nullptr;
        std::vector<gp_Trsf> places;
        const QymStatus holds = qym_tree_holds(*ask, places);
        if (!qym_is_ok(holds)) return holds;
        return qym_locked(QymShared::Exchange, [&]() -> QymStatus {
            std::ostringstream os(std::ios::binary);
            bool written = false;
            switch (ask->format) {
                case QymFormat::Step: written = qym_write_step(*ask, places, os); break;
                case QymFormat::Iges: written = qym_write_iges(*ask, places, os); break;
                default: return qym_fault("exchange/write", "a format of no known code");
            }
            if (!written)
                return qym_refuse(QymReason::FileWriteFailed, "exchange/write", "the writer of the format failed");
            const std::string text = os.str();
            return qym_hand_out(qym_rows_of(std::vector<uint8_t>(text.begin(), text.end())), bytes, "exchange/write");
        });
    });
}

}  // extern "C"
