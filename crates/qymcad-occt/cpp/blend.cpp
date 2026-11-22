// FILLETS AND CHAMFERS OF NAMED EDGES: `qym_build_fillet` and `qym_build_chamfer`. One builds a blend at the size
// asked or refuses in words; the step back, the limiting construction and the edge-by-edge trials are the door's.
// A blend that meets the seam of a round face at the end of an edge is tried on the body with that seam moved half a
// turn away (`blend_seams.cpp`), and every result is checked to stand inside its body and keep a volume.

#include "build.hpp"

#include <BRepCheck_Analyzer.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <ChFiDS_ErrorStatus.hxx>
#include <BRep_Tool.hxx>
#include <TopExp.hxx>
#include <TopoDS_Shape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ShapeMapHasher.hxx>
#include <NCollection_IndexedDataMap.hxx>
#include <NCollection_IndexedMap.hxx>
#include <TopoDS.hxx>

#include <OSD_Parallel.hxx>

#include <algorithm>
#include <cmath>
#include <type_traits>
#include <map>
#include <string>
#include <NCollection_List.hxx>
#include <NCollection_Map.hxx>
#include "collections.hpp"

namespace {

/// Which blend is built.
enum class BlendForm { Fillet, Chamfer };

/// WHAT A BLEND IS ASKED: its form and size as the request holds them, the names of its edges, how far it may reach
/// past its body (its largest size), and whether the edges asked are every edge that can carry one.
struct BlendJob {
    const QymContext* cx;
    BlendForm form;
    const QymFilletRadius* radius;
    const QymChamferSize* chamfer;
    std::vector<QymName> names;
    double reach;
    QymEdgeScope scope;
    const char* step;
    /// The labels of the faces a chamfer's first leg lies on, by the bits of the name an edge was asked by - one for
    /// each piece of an edge cut in pieces: the face of the edge the side asked names ([`qym_reference_pair`]) in the
    /// body as handed. The body with its seams moved walks its faces in another order - measured on a tube cut
    /// partway at its seam, a bevel of 0.5 x 0.3 took its legs the other way round, 329.559264 mm^3 against 329.565563
    /// turned away - so the face is found there by this label.
    std::map<uint64_t, std::vector<QymLabel>> sides;
    /// How far along tangent edges the blend reaches.
    QymChainReach chain = QymChainReach::Tangent;
    /// How far from a corner of three or more each rounding stops; zero for the corner as they meet there.
    double setback = 0.0;
};

/// Whether `chain` is a reach this bridge knows: the request is read once here, at its door.
bool chain_known(QymChainReach chain) {
    return chain == QymChainReach::Tangent || chain == QymChainReach::Asked;
}

/// The maker `mk` set as `job` asks: to reach along the tangent chain of the edges asked or the edges asked only, and,
/// a rounding, to stand its corners back from their vertices.
template <class Maker>
void propagate(Maker& mk, const BlendJob& job) {
    mk.SetTangentPropagation(job.chain == QymChainReach::Tangent);
    if constexpr (std::is_same_v<Maker, BRepFilletAPI_MakeFillet>) mk.SetCornerSetback(job.setback);
}

/// Whether the body a blend is tried on has had its seams moved: the result is then glued along the lines the moving
/// left, and it is tried no further.
enum class Seams { AsHanded, Moved };

/// A blend tried: `Ok` with the result, or the refusal.
struct Tried {
    QymStatus status;
    std::unique_ptr<QymShape> made;
};

/// An edge of a body a blend was asked of: the edge, its place in the ask, and the name it was asked by.
struct AskedEdge {
    TopoDS_Edge edge;
    uint32_t place;
    QymName name;
};

/// The edges of a body carrying the names asked - every edge carrying one, so the pieces of an edge cut in two all
/// take the blend - and how many names no edge carries and how many edges carry a name of the document.
struct BlendEdges {
    std::vector<AskedEdge> edges;
    uint32_t missing;
    uint32_t held;
};

BlendEdges edges_named(const QymShape& body, const std::vector<QymName>& names) {
    const QymByName by = qym_find_by_name(body, TopAbs_EDGE, names.data(), names.size());
    BlendEdges found{{}, by.lost.missing, by.lost.held};
    for (const QymFoundByName& one : by.found)
        found.edges.push_back(AskedEdge{TopoDS::Edge(one.element), one.place, one.name});
    return found;
}

/// The edges of a lookup.
std::vector<TopoDS_Edge> edges_of(const BlendEdges& found) {
    std::vector<TopoDS_Edge> out;
    for (const AskedEdge& one : found.edges) out.push_back(one.edge);
    return out;
}

QymShapeAncestors faces_of_edges(const TopoDS_Shape& body) {
    QymShapeAncestors e2f;
    TopExp::MapShapesAndAncestors(body, TopAbs_EDGE, TopAbs_FACE, e2f);
    return e2f;
}

/// AN EDGE A BLEND CAN RUN ALONG: not the point of a pole (no line at all), not the seam of a round face (the face
/// meets itself there, nothing to round), and with a face on either side. Handed to the kernel, the bevel of every edge
/// of a ball cut by a quarter crashed the program outright (SIGSEGV in the corner of three bevels at the pole). An edge
/// closed on one of its faces and bounding another is still an edge: the cut lying along a seam leaves one so, and
/// that is what the moving of seams is for.
bool bladeable(const TopoDS_Edge& e, const QymShapeAncestors& e2f) {
    if (BRep_Tool::Degenerated(e) || !e2f.Contains(e)) return false;
    const QymShapeList& faces = e2f.FindFromKey(e);
    return faces.Extent() == 2 && !faces.First().IsSame(faces.Last());
}

/// AN EDGE ALONG A SEAM: closed on a round face - the face comes round to it from both sides - and bounding another face
/// too. The cut lying on the seam of a round face leaves its edge so; the kernel handed one crashes outright in the
/// corner of three bevels at a pole (SIGSEGV), and elsewhere fails, so its seam is moved before the blend is tried.
bool along_a_seam(const QymShape& body, const BlendEdges& found) {
    const QymShapeAncestors e2f = faces_of_edges(body.shape);
    for (const AskedEdge& one : found.edges) {
        if (!e2f.Contains(one.edge)) continue;
        const QymShapeList& faces = e2f.FindFromKey(one.edge);
        if (faces.Extent() != 2 || faces.First().IsSame(faces.Last())) continue;
        if (BRep_Tool::IsClosed(one.edge, TopoDS::Face(faces.First())) ||
            BRep_Tool::IsClosed(one.edge, TopoDS::Face(faces.Last())))
            return true;
    }
    return false;
}

/// The reference face of a chamfer of two legs or of a leg and an angle, or null for the symmetric form.
const QymReferenceFace* reference_of(const QymChamferSize& size) {
    switch (size.tag) {
        case QymChamferSizeTag::TwoLegs: return &size.two_legs.from;
        case QymChamferSizeTag::LegAndAngle: return &size.leg_and_angle.from;
        case QymChamferSizeTag::Equal: return nullptr;
    }
    return nullptr;
}

/// The faces of `body` labelled with the document's name `name`.
std::vector<TopoDS_Face> faces_named(const QymShape& body, QymName name) {
    std::vector<TopoDS_Face> out;
    for (const QymFoundByName& one : qym_find_by_name(body, TopAbs_FACE, name).found)
        out.push_back(TopoDS::Face(one.element));
    return out;
}

/// HOW FAR A BLEND THE KERNEL DID NOT BUILD CAME, as the kernel tells it, for a rounding and a bevel alike: a vertex
/// where the blends could not be joined first, then the stage the first faulty chain of edges stopped at (no start on
/// the faces, a walk stopped, a twisted surface); `NotBuilt` where it says nothing. The index of a faulty chain is
/// checked against the chains the builder holds before it is read: one past them carries no spine and is dereferenced
/// unchecked by the kernel. Reported behaviour: a rounding refused read its faulty chain past the chains held and the
/// program fell.
template <class Maker>
QymBlendCame stage_of(const Maker& mk) {
    if (mk.NbFaultyVertices() > 0) return QymBlendCame::Corner;
    for (int i = 1; i <= mk.NbFaultyContours(); ++i) {
        const int contour = mk.FaultyContour(i);
        if (contour < 1 || contour > mk.NbContours()) continue;
        switch (mk.StripeStatus(contour)) {
            case ChFiDS_StartsolFailure: return QymBlendCame::NoStart;
            case ChFiDS_WalkingFailure: return QymBlendCame::WalkStopped;
            case ChFiDS_TwistedSurface: return QymBlendCame::Twisted;
            case ChFiDS_Ok:
            case ChFiDS_Error: break;
        }
    }
    return QymBlendCame::NotBuilt;
}

/// THE WORDS THE KERNEL GAVE for a blend it did not build: those of the first faulty vertex, else of the first faulty
/// chain of edges (the message of the exception that stopped it, as the kernel keeps it); empty where it said nothing.
template <class Maker>
std::string told_by(const Maker& mk) {
    for (int i = 1; i <= mk.NbFaultyVertices(); ++i) {
        const TCollection_AsciiString said = mk.FaultyVertexMessage(i);
        if (!said.IsEmpty()) return said.ToCString();
    }
    for (int i = 1; i <= mk.NbFaultyContours(); ++i) {
        const int contour = mk.FaultyContour(i);
        if (contour < 1 || contour > mk.NbContours()) continue;
        const TCollection_AsciiString said = mk.StripeMessage(contour);
        if (!said.IsEmpty()) return said.ToCString();
    }
    return std::string();
}

/// THE REFUSAL OF A BLEND THE KERNEL DID NOT BUILD: a symmetric chamfer whose leg the faces cannot hold says its leg,
/// and not the stage the kernel stopped at; every other blend says which edges it was asked and the stage.
QymStatus not_built(const BlendJob& job, const char* where, const char* what,
                    QymBlendCame came = QymBlendCame::NotBuilt) {
    QymReasonFacts facts = qym_facts();
    if (job.form == BlendForm::Chamfer && job.chamfer->tag == QymChamferSizeTag::Equal) {
        facts.chamfer_too_big.leg = job.chamfer->equal.leg;
        return qym_refuse_with(QymReason::ChamferTooBig, facts, where, what);
    }
    facts.blend_not_built.scope = job.scope;
    facts.blend_not_built.came = came;
    return qym_refuse_with(QymReason::BlendNotBuilt, facts, where, what);
}

/// THE FACES A BLEND MAKES, LABELLED BY ITS RECIPE. The surface a fillet or a chamfer builds has no source in the
/// recipe but the edge it grew from, a corner patch none but the vertex where blended edges meet: a fillet and a
/// chamfer are labelled alike (measured on a scenario document: a chamfer labelling nothing left 6 faces with no
/// source). The surface of edge `k` of the ask is `Blend` after the edge's name; a corner patch is `Corner` of the
/// lowest place among the edges asked meeting at its vertex, piece 0 at the start of that edge as it runs and 1 at its
/// end (labelled after the edge alone, the patches at the two ends of one edge took one label and the second became a
/// piece of the first, by the order the vertices were walked in, measured on the corners of a cube).
void label_blend_faces(BRepBuilderAPI_MakeShape& mk, const QymShape& body, const BlendEdges& found, size_t asked,
                       QymShape& made) {
    QymShapeSet done;
    std::map<uint32_t, uint32_t> surface_pieces;
    for (const AskedEdge& one : found.edges) {
        uint32_t& piece = surface_pieces[one.place];
        const QymLabel label = qym_role_after(QymFaceRole::Blend, one.place, 0, one.name);
        for (QymShapeList::Iterator it(mk.Generated(one.edge)); it.More(); it.Next()) {
            if (it.Value().IsNull() || it.Value().ShapeType() != TopAbs_FACE || !done.Add(it.Value())) continue;
            qym_give_piece(made, it.Value(), label, piece);
        }
    }
    QymPlaces place_of;
    for (const AskedEdge& one : found.edges)
        if (!place_of.IsBound(one.edge)) place_of.Bind(one.edge, one.place);
    QymShapeAncestors v2e;
    TopExp::MapShapesAndAncestors(body.shape, TopAbs_VERTEX, TopAbs_EDGE, v2e);
    std::map<uint32_t, uint32_t> corner_pieces;
    for (int vi = 1; vi <= v2e.Extent(); ++vi) {
        const TopoDS_Shape& vertex = v2e.FindKey(vi);
        const uint32_t* lowest = nullptr;
        TopoDS_Shape lowest_edge;
        for (QymShapeList::Iterator it(v2e.FindFromIndex(vi)); it.More(); it.Next()) {
            const uint32_t* at = place_of.Seek(it.Value());
            if (at != nullptr && (lowest == nullptr || *at < *lowest)) {
                lowest = at;
                lowest_edge = it.Value();
            }
        }
        if (lowest == nullptr) continue;
        const bool at_start = TopExp::FirstVertex(TopoDS::Edge(lowest_edge), false).IsSame(vertex);
        const uint32_t end = at_start ? 0U : 1U;
        uint32_t& piece = corner_pieces[*lowest * 2U + end];
        const QymLabel label = qym_role(QymFaceRole::Corner, *lowest, end);
        for (QymShapeList::Iterator it(mk.Generated(vertex)); it.More(); it.Next()) {
            if (it.Value().IsNull() || it.Value().ShapeType() != TopAbs_FACE || !done.Add(it.Value())) continue;
            qym_give_piece(made, it.Value(), label, piece);
        }
    }
    // THE EDGES THE BLEND PICKED UP ON ITS OWN: the kernel continues a surface across tangent neighbours, and those faces
    // are generated by an edge no one named. Their recipe is the same, the surface after its edge, labelled with the
    // place past the ask; without it 2 to 4 faces an operation were left with no source (measured). Only an edge whose
    // name no other edge of the body carries: two edges sharing one name gave their surfaces one label, and a reference
    // led to two faces (measured: a mirror gave 7 such pairs of 20 edges).
    std::map<uint64_t, uint32_t> carried;
    QymShapeIndex edges;
    TopExp::MapShapes(body.shape, TopAbs_EDGE, edges);
    for (int i = 1; i <= edges.Extent(); ++i) {
        const QymLabel* label = body.edges.Seek(edges(i));
        if (label != nullptr && label->kind == QymLabelKind::Named) ++carried[label->name.bits];
    }
    const uint32_t past_the_ask = static_cast<uint32_t>(asked);
    for (int i = 1; i <= edges.Extent(); ++i) {
        const QymLabel* label = body.edges.Seek(edges(i));
        if (label == nullptr || label->kind != QymLabelKind::Named || carried[label->name.bits] != 1) continue;
        if (place_of.IsBound(edges(i))) continue;
        uint32_t piece = 0;
        const QymLabel surface = qym_role_after(QymFaceRole::Blend, past_the_ask, 0, label->name);
        for (QymShapeList::Iterator it(mk.Generated(edges(i))); it.More(); it.Next()) {
            const TopoDS_Shape& face = it.Value();
            if (face.IsNull() || face.ShapeType() != TopAbs_FACE) continue;
            const QymLabel* has = made.faces.Seek(face);
            if (made.split_of.IsBound(face) || (has != nullptr && qym_label_is_recipe(*has)) || !done.Add(face)) {
                ++piece;
                continue;
            }
            qym_give_piece(made, face, surface, piece);
        }
    }
}

/// The radius at a vertex of a fillet of radii at vertices: the radius given at the nearest point within `within`,
/// the fallback where none is that near.
double radius_at(const QymVertexRadii& radii, const gp_Pnt& p) {
    double best = radii.within;
    double out = radii.fallback;
    for (const QymRadiusAt& at : qym_items(radii.at)) {
        const double d = p.Distance(qym_pnt(at.at));
        if (d <= best) {
            best = d;
            out = at.radius;
        }
    }
    return out;
}

/// The edges asked added to a fillet: a constant radius, or a radius per vertex which the kernel carries along each
/// edge as a linear law from its first end to its last. The radius is set at a vertex rather than at the ends of an
/// edge: a set of edges has no direction, and neighbours meeting at one vertex then meet at one radius. The edges that
/// can carry a blend only; their count.
size_t add_fillet_edges(BRepFilletAPI_MakeFillet& mk, const QymFilletRadius& radius, const BlendEdges& found,
                        const QymShapeAncestors& e2f) {
    size_t added = 0;
    QymShapeSet seen;
    for (const AskedEdge& one : found.edges) {
        if (!seen.Add(one.edge) || !bladeable(one.edge, e2f)) continue;
        if (radius.tag == QymFilletRadiusTag::Constant) {
            mk.Add(radius.constant.radius, one.edge);
        } else {
            const TopoDS_Vertex v0 = TopExp::FirstVertex(one.edge, true);
            const TopoDS_Vertex v1 = TopExp::LastVertex(one.edge, true);
            if (v0.IsNull() || v1.IsNull()) continue;
            mk.Add(radius_at(radius.at_vertices, BRep_Tool::Pnt(v0)), radius_at(radius.at_vertices, BRep_Tool::Pnt(v1)),
                   one.edge);
        }
        ++added;
    }
    return added;
}

/// The edges asked added to a chamfer. The reference face of an edge - the face its first leg lies on, the face its
/// angle is measured from - is the face of its pair the side asked names ([`qym_reference_pair`]: by the axes, or by
/// the walk for a chamfer of a released file), and the face named where it is one of the two (otherwise the first). The edges that can carry a blend only; their
/// count.
size_t add_chamfer_edges(BRepFilletAPI_MakeChamfer& mk, const QymShape& body, const BlendJob& job,
                         const BlendEdges& found, const QymShapeAncestors& e2f) {
    const QymChamferSize& size = *job.chamfer;
    const QymReferenceFace* from = reference_of(size);
    std::vector<TopoDS_Face> named;
    if (from != nullptr && from->tag == QymReferenceFaceTag::Face) {
        named = faces_named(body, from->face.face);
    }
    size_t added = 0;
    QymShapeSet seen;
    for (const AskedEdge& one : found.edges) {
        if (!seen.Add(one.edge) || !bladeable(one.edge, e2f)) continue;
        if (from == nullptr) {
            mk.Add(size.equal.leg, one.edge);
            ++added;
            continue;
        }
        const QymShapeList& faces = e2f.FindFromKey(one.edge);
        TopoDS_Face reference = qym_reference_pair(faces, from->tag).first;
        // the face of the two whose label the body as handed gave the reference, where one and only one has it: two
        // faces of one label tell nothing, and the axes stand
        const auto side = job.sides.find(one.name.bits);
        if (side != job.sides.end()) {
            const auto referred = [&](const TopoDS_Shape& face) {
                const QymLabel* has = body.faces.Seek(face);
                if (has == nullptr) return false;
                for (const QymLabel& label : side->second)
                    if (qym_same_label(*has, label)) return true;
                return false;
            };
            const bool first = referred(faces.First());
            const bool last = referred(faces.Last());
            if (first != last) reference = TopoDS::Face(first ? faces.First() : faces.Last());
        }
        for (const TopoDS_Face& face : named)
            for (QymShapeList::Iterator it(faces); it.More(); it.Next())
                if (it.Value().IsSame(face)) reference = TopoDS::Face(it.Value());
        if (size.tag == QymChamferSizeTag::TwoLegs)
            mk.Add(size.two_legs.first, size.two_legs.second, one.edge, reference);
        else
            mk.AddDA(size.leg_and_angle.leg, size.leg_and_angle.angle, one.edge, reference);
        ++added;
    }
    return added;
}

/// THE BLEND BUILT ON `body` and labelled: the edges named looked up again on it (a body with its seams moved carries
/// them on other edges), added, built one blend at a time across the process (`QymShared::Blend`), and the result
/// passed through the door of results. Built but not sound is a failure too: a rounding against a seam that goes
/// straight on from the end of its edge comes back as a body the check refuses.
template <class Maker>
Tried finish(Maker& mk, size_t added, const QymShape& body, const BlendJob& job, const BlendEdges& found, Seams seams) {
    if (added == 0) return Tried{not_built(job, "blend/edges", "no edge asked can carry a blend"), nullptr};
    qym_build_alone(QymShared::Blend, mk);
    if (!mk.IsDone()) {
        const std::string told = told_by(mk);
        const char* what = told.empty() ? "the kernel could not blend these edges at this size" : told.c_str();
        return Tried{not_built(job, "blend/build", what, stage_of(mk)), nullptr};
    }
    QymBuilderHistory history(mk);
    QymResultSpec spec;
    spec.operands.push_back(QymOperand{&body, QymCarry::Everything, "blend"});
    // the lines the moving of seams left are glued away: the part keeps the faces it had, with the blend on it
    spec.unify = seams == Seams::Moved ? QymUnify::Merge : QymUnify::Keep;
    spec.recipe = [&](QymShape& made, QymCounters&) { label_blend_faces(mk, body, found, job.names.size(), made); };
    std::unique_ptr<QymShape> made = qym_result(history, mk.Shape(), spec);
    if (!made) return Tried{qym_fault("blend/result", "the kernel reported success and returned nothing"), nullptr};
    if (seams == Seams::Moved) {
        qym_heal_pinched_faces(*job.cx, *made);
        qym_forget_memos(*made);
    }
    // A FACE EATEN DOWN TO NOTHING, left standing as a face of no area, is taken out first: a wall of an L 2 thick, the
    // two upper edges of its outer corner rounded R2, came back broken at 726.430669 mm^3 with ten faces and the heal
    // left it so; with the crack taken out, nine faces, sound, the same volume.
    if (qym_validity(*made) == QymValidity::Broken &&
        !qym_drop_slivers(*job.cx, *made, QYM_CRACK_WIDTH_FLOOR).has_value())
        return Tried{qym_fault("blend/slivers", "the blend with its eaten face taken out came back with no result"),
                     nullptr};
    // A ROUNDING OR A BEVEL OF AN EDGE RUNNING INTO THE POLE OF A BALL comes back with a face its check calls wrongly
    // turned, the geometry right: a quarter cut out of a ball of R5 through its poles, a rounding R0.5 of the edge on
    // the cut, 391.726264 mm^3 before and after the heal, and 391.726271 with the ball turned so that no pole lies on
    // the edge. Healed where the heal keeps the volume; refused where it does not.
    if (qym_validity(*made) == QymValidity::Broken) {
        QymHealed heal =
            qym_healed(*job.cx, *made, QymHealAsk{"blend/heal", QymRepairAsk::Value, QymHealCheck::KeepingVolume});
        if (heal.fault == QymHealFault::OverCeiling) return Tried{qym_over_ceiling(heal, "blend/heal"), nullptr};
        std::unique_ptr<QymShape> healed = std::move(heal.shape);
        if (!healed) {
            const char* what = "the kernel gave a blend that is not a sound solid";
            return Tried{not_built(job, "blend/check", what, QymBlendCame::NotSound), nullptr};
        }
        made = std::move(healed);
    }
    return Tried{qym_ok(), std::move(made)};
}

/// The blend of `job` tried once on `body`.
Tried attempt(const QymShape& body, const BlendJob& job, Seams seams) {
    const BlendEdges found = edges_named(body, job.names);
    const QymShapeAncestors e2f = faces_of_edges(body.shape);
    if (job.form == BlendForm::Fillet) {
        BRepFilletAPI_MakeFillet mk(body.shape);
        propagate(mk, job);
        const size_t added = add_fillet_edges(mk, *job.radius, found, e2f);
        return finish(mk, added, body, job, found, seams);
    }
    BRepFilletAPI_MakeChamfer mk(body.shape);
    propagate(mk, job);
    const size_t added = add_chamfer_edges(mk, body, job, found, e2f);
    return finish(mk, added, body, job, found, seams);
}

/// A box of `shape` by `method` through the question of boxes; false where it holds nothing or was not measured.
bool box_of(const QymContext& cx, const QymShape& shape, QymBoxMethod method, QymBoundsOut& box) {
    const QymBoundsAsk ask{&shape, method};
    return qym_is_ok(qym_ask_bounds(&cx, &ask, &box)) && box.state == QymBoxState::Spanned;
}

/// How far `b` stands past `a` on any side.
double past(const QymBoundsOut& a, const QymBoundsOut& b) {
    return std::max({a.min.x - b.min.x, a.min.y - b.min.y, a.min.z - b.min.z, b.max.x - a.max.x, b.max.y - a.max.y,
                     b.max.z - a.max.z, 0.0});
}

double diagonal(const QymBoundsOut& a) {
    return gp_Pnt(a.min.x, a.min.y, a.min.z).Distance(gp_Pnt(a.max.x, a.max.y, a.max.z));
}

/// A BLEND OF EDGES STAYS IN ITS BODY. A fillet or a chamfer takes material off a convex edge and puts it into a
/// concave corner: either way the result stands inside the box of the body it was made from - give or take `reach`,
/// the size of the blend - and its volume stays above zero and within that box. OCCT answers some limiting cases with
/// a body that does neither and that its check calls sound: a rounding of R1.99999996 on the arc of an R10 rounding
/// ending in the corners of two chamfers that ate their faces came back 3.6e6 mm^3, reaching 590 mm out of a block of
/// 48,916 mm^3.
///
/// The two boxes are read off the poles first, which stand round the geometry by millimetres, both the same way: the
/// box of the poles of every sound fillet of a propeller stood past it, so a result whose poles stand within a
/// twentieth of the size of the body past its poles is taken. Past that, the exact box of the source whole and of the
/// faces the blend made or trimmed - the faces it kept stand where they stood. The bodies refused stand hundreds of
/// millimetres past.
QymStatus kept_in(const QymContext& cx, const QymShape& source, const QymShape& made, double reach) {
    QymBoundsOut a{};
    QymBoundsOut b{};
    const auto limit = [&](const QymBoundsOut& box) { return std::abs(reach) + 1e-3 * std::max(diagonal(box), 1.0); };
    const bool within = box_of(cx, source, QymBoxMethod::Poles, a) && box_of(cx, made, QymBoxMethod::Poles, b) &&
                        past(a, b) <= limit(a) + 0.05 * diagonal(a);
    if (!within && box_of(cx, source, QymBoxMethod::Exact, a)) {
        const double beyond = box_of(cx, made, QymBoxMethod::NewFaces, b) ? past(a, b) : 0.0;
        if (beyond > limit(a)) {
            QymReasonFacts facts = qym_facts();
            facts.blend_past_body.beyond = beyond;
            return qym_refuse_with(QymReason::BlendPastBody, facts, "blend/check",
                                   ("the kernel gave a body standing " + std::to_string(beyond) +
                                    " mm past the body it blends")
                                       .c_str());
        }
    }
    // THE BLEND OF A BODY KEEPS A VOLUME: above zero and within the box of the body it was made from
    if (!box_of(cx, source, QymBoxMethod::Loose, a)) return qym_ok();
    const double before = qym_rough_volume(source, cx);
    const double after = qym_rough_volume(made, cx);
    const double room = (a.max.x - a.min.x) * (a.max.y - a.min.y) * (a.max.z - a.min.z);
    if (before > 0.0 && (after <= 0.0 || after > room)) {
        QymReasonFacts facts = qym_facts();
        facts.blend_volume_wrong.before = before;
        facts.blend_volume_wrong.after = after;
        return qym_refuse_with(QymReason::BlendVolumeWrong, facts, "blend/check",
                               "the kernel gave a body of no volume or of more than its box holds");
    }
    return qym_ok();
}

/// Whether the edges asked are every edge of the body that can carry a blend.
QymEdgeScope scope_of(const QymShape& body, const BlendEdges& found) {
    const QymShapeAncestors e2f = faces_of_edges(body.shape);
    QymShapeSet asked;
    for (const AskedEdge& one : found.edges) asked.Add(one.edge);
    for (int i = 1; i <= e2f.Extent(); ++i)
        if (bladeable(TopoDS::Edge(e2f.FindKey(i)), e2f) && !asked.Contains(e2f.FindKey(i)))
            return QymEdgeScope::TheseEdges;
    return QymEdgeScope::EveryEdge;
}

/// THE BLEND OF `job` ON THE BODY HANDED, from the checks of the request to the result handed out.
QymStatus blend(const QymContext& cx, const QymShape& handed, BlendJob& job, QymShape** out) {
    if (job.names.empty()) return qym_nothing_named(QymNamed::Edges, job.step);
    if (qym_kind_of(handed.shape) != QymBodyKind::Solid)
        return qym_refuse(QymReason::NeedsSolid, job.step, "only a solid takes a blend");
    if (!TopExp_Explorer(handed.shape, TopAbs_EDGE).More())
        return qym_refuse(QymReason::BodyHasNoEdges, job.step, "the body has no edges at all");
    const BlendEdges found = edges_named(handed, job.names);
    if (found.edges.empty())
        return qym_names_lost(QymReason::EdgesNotFound, QymLostFacts{found.missing, found.held}, job.step);
    job.scope = scope_of(handed, found);
    const QymReferenceFace* from = job.chamfer != nullptr ? reference_of(*job.chamfer) : nullptr;
    if (from != nullptr && from->tag != QymReferenceFaceTag::Face) {
        const QymShapeAncestors e2f = faces_of_edges(handed.shape);
        for (const AskedEdge& one : found.edges) {
            if (!e2f.Contains(one.edge)) continue;
            const QymShapeList& faces = e2f.FindFromKey(one.edge);
            const TopoDS_Face reference = qym_reference_pair(faces, from->tag).first;
            const QymLabel* label = handed.faces.Seek(reference);
            if (label != nullptr) job.sides[one.name.bits].push_back(*label);
        }
    }
    // AN EDGE ALONG A SEAM IS BLENDED ON THE BODY WITH ITS SEAMS MOVED OFF FIRST, as the released program took it. The
    // cut lying on the seam leaves its edge with two traces on the round face though the face meets it once; handed as
    // it is the kernel crashes in the corner of three bevels at a pole, and a copy of the body - which keeps the trace
    // the face uses - builds blends that are not the blend: measured on a ball of R5 with the quarter at its seam cut out,
    // a bevel of 0.5 on the copy reached 1.45 mm past the body and was refused (`BlendPastBody`), a rounding by vertices
    // 1.00 mm past, a bevel of 0.5 x 0.3 1.80 mm past; on the body with its seam moved the bevel leaves 452.2424 mm^3,
    // the volume of the same bevel with the quarter turned half a turn away from the seam (452.2424) and of the released
    // program (452.24).
    const bool on_seam = along_a_seam(handed, found);
    const QymShape own = qym_own_copy(handed);
    Tried moved_try{qym_ok(), nullptr};
    bool moved_tried = false;
    if (on_seam) {
        // the seams are read and moved on the body as handed: the copy loses the second trace that tells the edge lies
        // on the seam. Reported behaviour: the seam is moved ON THE HELD SOURCE BODY, which is the remembered result
        // of the node before this one, and a held shape is never to change; the move belongs on a copy that keeps the
        // closure of the seam (`BRepBuilderAPI_Copy` with its geometry copied, or `BRepTools_ReShape` on a copy),
        // checked by a probe that hashes the source before and after a blend
        std::unique_ptr<QymShape> moved = qym_blend_seams_moved_off(cx, handed, edges_of(found));
        if (moved) {
            moved_tried = true;
            moved_try = attempt(*moved, job, Seams::Moved);
            if (qym_is_ok(moved_try.status) && qym_is_ok(kept_in(cx, handed, *moved_try.made, job.reach)))
                return qym_hand_out(std::move(moved_try.made), out, job.step);
        }
    }
    // EVERY OTHER BLEND, and one along a seam the moving did not carry, is tried on a copy: measured on a quarter cut out
    // at the seam, a rounding R0.5, a bevel of 0.5, a bevel of 0.5 x 0.3 and every edge rounded R0.3, the body as handed
    // refused all four on a cone and three on a torus; the copy took them all, each within 1e-6 of the volume of the same
    // blend turned half a turn from the seam, every edge of the cone within 1e-5 (229.425569 against 229.424571 mm^3):
    // the patch the kernel fills a corner of three roundings with follows the order of its sides
    Tried tried = attempt(own, job, Seams::AsHanded);
    if (!qym_is_ok(tried.status) && on_seam) {
        if (!moved_tried)
            return qym_refuse(QymReason::BlendSeamStuck, "blend/seam",
                              "an edge lies along the seam of a round face, and the seam could not be moved off it");
        if (!qym_is_ok(moved_try.status)) tried = std::move(moved_try);
    } else if (!qym_is_ok(tried.status)) {
        // a seam on the end of an edge is moved away and the blend tried once more; a fault in that second try leaves
        // the first refusal standing, the fault's words joined to its own
        try {
            OCC_CATCH_SIGNALS
            std::unique_ptr<QymShape> moved = qym_blend_seams_moved_off(cx, own, edges_of(edges_named(own, job.names)));
            if (moved) {
                Tried again = attempt(*moved, job, Seams::Moved);
                if (qym_is_ok(again.status)) tried = std::move(again);
            }
        } catch (Standard_Failure const& failure) {
            const char* said = failure.what();
            const std::string words = std::string(tried.status.detail.text, tried.status.detail.len) +
                                      "; off the seams: " + (said != nullptr ? said : "a fault with no words");
            return qym_refuse_with(tried.status.reason, tried.status.facts, "blend/seam", words.c_str());
        }
    }
    if (!qym_is_ok(tried.status)) return tried.status;
    const QymStatus kept = kept_in(cx, handed, *tried.made, job.reach);
    if (!qym_is_ok(kept)) return kept;
    return qym_hand_out(std::move(tried.made), out, job.step);
}

/// The names of a request's list of edges.
std::vector<QymName> names_of(const QymSlice<QymName>& edges) {
    std::vector<QymName> out;
    for (const QymName& name : qym_items(edges)) out.push_back(name);
    return out;
}

}  // namespace

extern "C" QymStatus qym_build_fillet(const QymContext* cx, const QymFilletAsk* ask, QymShape** out) noexcept {
    return qym_guarded("fillet", [&]() -> QymStatus {
        if (out != nullptr) *out = nullptr;
        const QymStatus need = qym_need("fillet", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "fillet");
        if (!qym_slice_ok(ask->edges)) return qym_fault("fillet", "a list of edges with items behind a null pointer");
        double reach = 0.0;
        if (ask->radius.tag == QymFilletRadiusTag::Constant) {
            reach = ask->radius.constant.radius;
            if (!(reach > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
        } else if (ask->radius.tag == QymFilletRadiusTag::AtVertices) {
            const QymVertexRadii& radii = ask->radius.at_vertices;
            if (!qym_slice_ok(radii.at)) return qym_fault("fillet", "a list of radii with items behind a null pointer");
            if (!(radii.fallback > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
            reach = radii.fallback;
            for (const QymRadiusAt& at : qym_items(radii.at)) {
                if (!(at.radius > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
                reach = std::max(reach, at.radius);
            }
        } else {
            return qym_fault("fillet", "a fillet radius of no known form");
        }
        if (!chain_known(ask->chain)) return qym_fault("fillet", "a reach along tangent edges of no known form");
        if (!(ask->setback >= 0.0) || !std::isfinite(ask->setback))
            return qym_not_above_zero(QymSizeName::Distance, "fillet");
        BlendJob job{cx, BlendForm::Fillet, &ask->radius, nullptr, names_of(ask->edges), reach,
                     QymEdgeScope::TheseEdges, "fillet", {}, ask->chain, ask->setback};
        return blend(*cx, *ask->source, job, out);
    });
}

extern "C" QymStatus qym_build_chamfer(const QymContext* cx, const QymChamferAsk* ask, QymShape** out) noexcept {
    return qym_guarded("chamfer", [&]() -> QymStatus {
        if (out != nullptr) *out = nullptr;
        const QymStatus need = qym_need("chamfer", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "chamfer");
        if (!qym_slice_ok(ask->edges)) return qym_fault("chamfer", "a list of edges with items behind a null pointer");
        const QymChamferSize& size = ask->size;
        double reach = 0.0;
        switch (size.tag) {
            case QymChamferSizeTag::Equal:
                reach = size.equal.leg;
                if (!(reach > 0.0)) return qym_not_above_zero(QymSizeName::Leg, "chamfer");
                break;
            case QymChamferSizeTag::TwoLegs:
                if (!(size.two_legs.first > 0.0) || !(size.two_legs.second > 0.0))
                    return qym_not_above_zero(QymSizeName::Leg, "chamfer");
                reach = std::max(size.two_legs.first, size.two_legs.second);
                break;
            case QymChamferSizeTag::LegAndAngle:
                if (!(size.leg_and_angle.leg > 0.0)) return qym_not_above_zero(QymSizeName::Leg, "chamfer");
                if (!(size.leg_and_angle.angle > 0.0)) return qym_not_above_zero(QymSizeName::Angle, "chamfer");
                // the second leg is the one the angle makes from the first
                reach = std::max(size.leg_and_angle.leg,
                                 size.leg_and_angle.leg * std::abs(std::tan(size.leg_and_angle.angle)));
                break;
            default: return qym_fault("chamfer", "a chamfer size of no known form");
        }
        const QymReferenceFace* from = reference_of(size);
        if (from != nullptr && from->tag == QymReferenceFaceTag::Face) {
            const QymByName by = qym_find_by_name(*ask->source, TopAbs_FACE, from->face.face);
            if (by.found.empty()) return qym_names_lost(QymReason::FacesNotFound, by.lost, "chamfer/reference");
        }
        if (!chain_known(ask->chain)) return qym_fault("chamfer", "a reach along tangent edges of no known form");
        BlendJob job{cx, BlendForm::Chamfer, nullptr, &size, names_of(ask->edges), reach,
                     QymEdgeScope::TheseEdges, "chamfer", {}, ask->chain};
        return blend(*cx, *ask->source, job, out);
    });
}

/// Whether the faces `made` lists are each sound.
bool sound(const QymShapeList& made) {
    for (QymShapeList::Iterator it(made); it.More(); it.Next())
        if (!BRepCheck_Analyzer(it.Value()).IsValid()) return false;
    return true;
}

/// WHETHER THE ONE EDGE OF `job` TAKES ITS ROUNDING ALONE on `body` at a glance: built by the kernel, and every face
/// the rounding made or changed sound. A glance that takes is left to the checks of the body that lands, which round
/// the edges again whole; one that refuses is tried again as `qym_build_fillet` tries it, with the seam at an end of the
/// edge moved and a broken face healed. The check of the whole body, the names and the box of the result were 70 ms
/// of the 90 ms a try took on a plate of 45 holes, where a face is checked in well under one.
bool takes_alone(const QymShape& body, const BlendJob& job) {
    const BlendEdges found = edges_named(body, job.names);
    if (found.edges.empty()) return false;
    BRepFilletAPI_MakeFillet mk(body.shape);
    propagate(mk, job);
    if (add_fillet_edges(mk, *job.radius, found, faces_of_edges(body.shape)) == 0) return false;
    qym_build_alone(QymShared::Blend, mk);
    if (!mk.IsDone()) return false;
    for (const AskedEdge& one : found.edges)
        if (!sound(mk.Generated(one.edge))) return false;
    for (TopExp_Explorer ex(body.shape, TopAbs_FACE); ex.More(); ex.Next())
        if (!sound(mk.Modified(ex.Current()))) return false;
    return true;
}

// EDGES ROUNDED ALONE, EACH ON ITS OWN: `qym_fillet_alone`. A fillet whose edges do not take together is told edge by
// edge - which edge takes the radius alone and which refuses it - and each try is the fillet of that one edge built
// by the kernel with the faces it made or changed checked (`takes_alone`); only whether it took comes back (1 took, 0
// refused). On the pool the tries run side by side: the kernel's build of a blend is one at a time across the process
// (`QymShared::Blend`), and the checks run beside the next build. Every try works on its own copy of the body, made
// here before the tries start: two threads reading one shape's caches would race. An edge along a seam is blended on
// the body as handed with its seam moved (`blend`), which no copy carries, so a list holding one is tried one after
// another on the body as handed, built, checked and judged as `qym_build_fillet` builds it.
extern "C" QymStatus qym_fillet_alone(const QymContext* cx, const QymAloneAsk* ask, uint32_t* took) noexcept {
    return qym_guarded("fillet/alone", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("fillet/alone", {{"null context", cx}, {"null request", ask}, {"null output", took}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "fillet/alone");
        if (!qym_slice_ok(ask->tries)) return qym_fault("fillet/alone", "a list of tries with items behind a null pointer");
        if (!chain_known(ask->chain)) return qym_fault("fillet/alone", "a reach along tangent edges of no known form");
        std::vector<QymAloneTry> tries;
        for (const QymAloneTry& one : qym_items(ask->tries)) tries.push_back(one);
        std::vector<QymName> names;
        for (const QymAloneTry& one : tries) names.push_back(one.edge);
        const QymShape& handed = *ask->source;
        const bool seam = along_a_seam(handed, edges_named(handed, names));
        const bool side_by_side = cx->parallel == QymParallel::Pool && !seam && tries.size() > 1;
        // a try on a thread of the pool runs on that thread alone: the pool is shared out over the tries
        QymContext lane = *cx;
        if (side_by_side) lane.parallel = QymParallel::OneThread;
        std::vector<QymShape> copies;
        if (side_by_side) copies.reserve(tries.size());
        // the glances one after another read one copy, as the tries side by side read a copy each
        const QymShape glance = !side_by_side && !seam ? qym_own_copy(handed) : QymShape{};
        if (side_by_side)
            for (size_t i = 0; i < tries.size(); ++i) copies.push_back(qym_own_copy(handed));
        const auto try_one = [&](int i) {
            const size_t at = static_cast<size_t>(i);
            QymFilletRadius radius{};
            radius.tag = QymFilletRadiusTag::Constant;
            radius.constant.radius = tries[at].radius;
            BlendJob job{&lane, BlendForm::Fillet, &radius, nullptr, {tries[at].edge}, tries[at].radius,
                         QymEdgeScope::TheseEdges, "fillet", {}, ask->chain};
            const QymShape& body = side_by_side ? copies[at] : handed;
            if (!seam) {
                bool takes = false;
                const QymStatus status = qym_guarded("fillet/alone", [&]() -> QymStatus {
                    if (!(tries[at].radius > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
                    takes = takes_alone(side_by_side ? copies[at] : glance, job);
                    return qym_ok();
                });
                if (qym_is_ok(status) && takes) {
                    took[at] = 1U;
                    return;
                }
            }
            QymShape* made = nullptr;
            const QymStatus status = qym_guarded("fillet/alone", [&]() -> QymStatus {
                if (!(tries[at].radius > 0.0)) return qym_not_above_zero(QymSizeName::Radius, "fillet");
                return blend(lane, body, job, &made);
            });
            delete made;
            took[at] = qym_is_ok(status) ? 1U : 0U;
        };
        if (side_by_side) {
            OSD_Parallel::For(0, static_cast<int>(tries.size()), try_one);
        } else {
            for (int i = 0; i < static_cast<int>(tries.size()); ++i) try_one(i);
        }
        return qym_ok();
    });
}

// THE CHECK THAT A BLEND STANDS WITHIN THE BODY IT BLENDS, asked of two held bodies: the check every result of a blend
// passes before it lands (`kept_in`), refused `BlendPastBody` where the result stands further past the body than
// `reach` and the size of the body allow.
extern "C" QymStatus qym_blend_kept_in(const QymContext* cx, const QymBlendKeptAsk* ask) noexcept {
    return qym_guarded("blend/check", [&]() -> QymStatus {
        const QymStatus need = qym_need("blend/check", {{"null context", cx}, {"null request", ask}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Source, "blend/check");
        if (!qym_alive(ask->made)) return qym_not_held(QymInput::Asked, "blend/check");
        return kept_in(*cx, *ask->source, *ask->made, ask->reach);
    });
}
