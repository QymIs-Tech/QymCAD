// THE JOB OF A BLEND AND ITS EDGES: what a fillet or a chamfer is asked (`BlendJob`), the edges of a body carrying the
// names asked, and the build of one blend through the door every try passes (`blend`) - shared by the blends of
// `blend.cpp` and the edges tried one at a time of `blend_alone.cpp`.

#pragma once

#include "blend_tools.hpp"
#include "build.hpp"
#include "collections.hpp"

#include <BRepFilletAPI_MakeChamfer.hxx>
#include <ChFi3d_Overflow.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>

#include <map>
#include <optional>
#include <set>
#include <memory>
#include <type_traits>
#include <vector>

namespace qym_blend {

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
    /// How far from a corner of three or more each rounding or bevel stops; zero for the corner as they meet there.
    double setback = 0.0;
    /// The curve across a rounding.
    QymFilletSection section = QymFilletSection::Circular;
    /// The shoulder of a conic section, in (0, 1).
    double rho = 0.0;
    /// The sizes of a chamfer given edges of their own, by the bits of the name an edge was asked by; every other edge
    /// takes `chamfer`.
    std::map<uint64_t, QymChamferSize> chamfer_own;
    /// The bits of the names of the edges asked whose first leg lies on the other face of their pair.
    std::set<uint64_t> turned;
    /// What the blend does where its contact runs off its face past an edge.
    QymOverflow overflow = QymOverflow::KeepEdge;
    /// The bits of the names of the edges whose contour keeps to its surface while the rest roll: those whose roll
    /// Auto found refused.
    std::set<uint64_t> kept_on_surface = {};
    /// The whole edges a span of each edge cut, whose laws of the radius run over the whole edge.
    std::vector<QymSpanWindow> windows = {};
};

/// Which way the legs of the edge asked by `name` lie in `job`.
inline QymLegTurn turn_of(const BlendJob& job, QymName name) {
    return job.turned.count(name.bits) > 0 ? QymLegTurn::Turned : QymLegTurn::AsAsked;
}

/// The size of a chamfer `job` gives the edge asked by `name`: its own, or the chamfer's.
inline const QymChamferSize& chamfer_of(const BlendJob& job, QymName name) {
    const auto own = job.chamfer_own.find(name.bits);
    return own != job.chamfer_own.end() ? own->second : *job.chamfer;
}

/// Whether `chain` is a reach this bridge knows: the request is read once here, at its door.
inline bool chain_known(QymChainReach chain) {
    return chain == QymChainReach::Tangent || chain == QymChainReach::Asked;
}

/// Whether `overflow` is a way of running off a face this bridge knows: read once at the door of the request.
inline bool overflow_known(QymOverflow overflow) {
    return overflow == QymOverflow::KeepEdge || overflow == QymOverflow::KeepSurface || overflow == QymOverflow::Auto;
}

/// The maker `mk` set to reach along the tangent chain of the edges asked, or the edges asked only, as `chain` says.
template <class Maker>
void reach_along(Maker& mk, QymChainReach chain) {
    mk.SetTangentPropagation(chain == QymChainReach::Tangent);
}

/// Whether the body a blend is tried on has had its seams moved: the result is then glued along the lines the moving
/// left, and it is tried no further.
enum class Seams { AsHanded, Moved };

/// A blend tried: `Ok` with the result, or the refusal and what the kernel told of each edge asked - one place an
/// edge asked, empty where the kernel was not asked or told nothing.
struct Tried {
    Tried(QymStatus told, std::unique_ptr<QymShape> result, std::vector<QymEdgeFault> edges = {})
        : status(told), made(std::move(result)), faults(std::move(edges)) {}
    QymStatus status;
    std::unique_ptr<QymShape> made;
    std::vector<QymEdgeFault> faults;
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

/// Whether the build of `mk` made a face of any edge of `found` or of a vertex it ends at: every edge of a box rounded
/// at half its least side comes back as the box swept by a ball, its faces made by the vertices alone.
inline bool made_a_face(BRepBuilderAPI_MakeShape& mk, const BlendEdges& found) {
    const auto any_face = [&](const TopoDS_Shape& from) {
        for (QymShapeList::Iterator it(mk.Generated(from)); it.More(); it.Next())
            if (!it.Value().IsNull() && it.Value().ShapeType() == TopAbs_FACE) return true;
        return false;
    };
    for (const AskedEdge& one : found.edges) {
        if (any_face(one.edge)) return true;
        for (TopExp_Explorer ex(one.edge, TopAbs_VERTEX); ex.More(); ex.Next())
            if (any_face(ex.Current())) return true;
    }
    return false;
}

/// The maker `mk` set as `job` asks: to reach along the tangent chain of the edges asked or the edges asked only, to
/// stand its corners back from their vertices, and to keep to the surface of a face past an edge or roll along it. A
/// job left to choose (Auto) is resolved by `blend`, which hands each try one of the two ways; reaching here it rolls,
/// the half of Auto tried first. The contours of the edges of `found` named in `kept_on_surface` keep to their surface
/// whatever the rest do.
template <class Maker>
void propagate(Maker& mk, const BlendJob& job, const BlendEdges& found) {
    reach_along(mk, job.chain);
    mk.SetCornerSetback(job.setback);
    mk.SetOverflow(job.overflow == QymOverflow::KeepSurface ? ChFi3d_KeepSurface : ChFi3d_KeepEdge);
    for (const AskedEdge& asked : found.edges)
        if (job.kept_on_surface.count(asked.name.bits) > 0) mk.SetOverflow(asked.edge, ChFi3d_KeepSurface);
}

/// THE RADII OF A VARIABLE FILLET LAID ON EVERY EDGE OF EVERY CONTOUR of `mk`, each at the end of the edge as the
/// contour runs: the kernel lays the first radius of an edge at the start of its spine (`SetRadius(R1, R2, IC, IinC)`),
/// and an edge runs its spine the way the contour does, not the way the body walks it. Reported behaviour: radii laid
/// by the body's own walk changed ends on an edge it walks backward. An edge further along a tangent chain takes the
/// radii of its own vertices, so neighbours meet at one radius. Between two radii the kernel's own law is S-shaped
/// (1.39 a quarter of the way from 1 to 3); an edge with radii along it of `found`, or a straight transition, takes its
/// law point by point. A name the body carries on several pieces lays its points on each piece by the share of that
/// piece; the middle piece of an edge a span cut (`windows`, from `qym_spans_cut`) reads the law laid over the whole
/// edge, by shares of its length; false where such a piece finds its whole edge no more (laid by its own share then
/// it would take radii silently wrong). Defined in `blend_varied.cpp`.
bool qym_varied_rounding(BRepFilletAPI_MakeFillet& mk, const QymVertexRadii& radii, const BlendEdges& found,
                         const std::vector<QymSpanWindow>& windows);

/// The edges of `body` carrying the names `names`.
inline BlendEdges edges_named(const QymShape& body, const std::vector<QymName>& names) {
    const QymByName by = qym_find_by_name(body, TopAbs_EDGE, names.data(), names.size());
    BlendEdges found{{}, by.lost.missing, by.lost.held};
    for (const QymFoundByName& one : by.found)
        found.edges.push_back(AskedEdge{TopoDS::Edge(one.element), one.place, one.name});
    return found;
}

/// The edges of a lookup.
inline std::vector<TopoDS_Edge> edges_of(const BlendEdges& found) {
    std::vector<TopoDS_Edge> out;
    for (const AskedEdge& one : found.edges) out.push_back(one.edge);
    return out;
}

/// The faces of every edge of `body`.
inline QymShapeAncestors faces_of_edges(const TopoDS_Shape& body) {
    QymShapeAncestors e2f;
    TopExp::MapShapesAndAncestors(body, TopAbs_EDGE, TopAbs_FACE, e2f);
    return e2f;
}

/// The edges of `found` added to the rounding `mk` at the radius of `job`, those that can carry one, a law over a whole
/// edge read on the piece a span cut; how many were added. Defined in `blend.cpp`.
/// Whether the chord turned of `job` lays both its legs on every edge `found` (blend_fillet_edges.cpp).
bool tilt_fits(const QymShape& body, const BlendJob& job, const BlendEdges& found, const QymShapeAncestors& e2f);

size_t add_fillet_edges(BRepFilletAPI_MakeFillet& mk, const QymShape& body, const BlendJob& job,
                        const BlendEdges& found, const QymShapeAncestors& e2f);

/// THE BLEND OF `job` ON `handed`, ITS WAY OF RUNNING OFF A FACE SET (not `Auto`): built and checked, or refused, what
/// the kernel told of each edge asked written to `faults`. Defined in `blend.cpp`.
QymStatus blend_once(const QymContext& cx, const QymShape& handed, BlendJob& job, QymShape** out,
                     QymEdgeFault* faults);

/// THE BLEND OF `job` BUILT on `handed` as `qym_build_fillet` and `qym_build_chamfer` build it - the seams moved where
/// an edge lies along one, the result checked to stand within the body - handed out in `out`; on a refusal of the
/// kernel what it told of each edge asked is written to `faults`, one place an edge asked. Defined in
/// `blend_overflow.cpp`.
QymStatus blend(const QymContext& cx, const QymShape& handed, BlendJob& job, QymShape** out, QymEdgeFault* faults);

/// The reference face of a chamfer of `size`, or none for one leg on both faces (blend.cpp).
const QymReferenceFace* reference_of(const QymChamferSize& size);

/// THE FACE THE LEGS OF THE EDGE ASKED BY `name` ARE MEASURED FROM in `job`: the reference face of its chamfer, or of a
/// fillet of two legs or of a chord turned; none for a blend of one size on both faces.
inline const QymReferenceFace* legs_from(const BlendJob& job, QymName name) {
    if (job.chamfer != nullptr) return reference_of(chamfer_of(job, name));
    if (job.radius != nullptr && job.radius->tag == QymFilletRadiusTag::TwoLegs) return &job.radius->two_legs.from;
    if (job.radius != nullptr && job.radius->tag == QymFilletRadiusTag::TiltedChord)
        return &job.radius->tilted_chord.from;
    return nullptr;
}

/// The faces of `body` the name `name` gives (blend.cpp).
std::vector<TopoDS_Face> faces_named(const QymShape& body, QymName name);

/// THE FACE THE FIRST LEG OF THE EDGE `one` LIES ON, its legs measured `from` in `job`: of its pair the face the side
/// asked names (`qym_reference_pair`), the face of the two whose label the body as handed gave the reference where one
/// and only one has it, the face named where it is one of the two, the other face for an edge turned. The one choice
/// a chamfer of two distances or of a leg and an angle and a fillet of two legs lay their first leg by
/// (blend_chamfer.cpp).
TopoDS_Face first_leg_face(const QymShape& body, const BlendJob& job, const QymReferenceFace& from,
                           const AskedEdge& one, const QymShapeList& faces);

/// Whether two sizes of a chamfer are one (blend_chamfer.cpp).
bool same_size(const QymChamferSize& a, const QymChamferSize& b);

/// Whether every contour of `mk` holds the edges asked of one size (blend_chamfer.cpp).
bool one_size_a_contour(const BRepFilletAPI_MakeChamfer& mk, const BlendJob& job, const BlendEdges& found);

/// The edges asked added to a chamfer, each at its size; their count (blend_chamfer.cpp).
size_t add_chamfer_edges(BRepFilletAPI_MakeChamfer& mk, const QymShape& body, const BlendJob& job,
                         const BlendEdges& found, const QymShapeAncestors& e2f);

/// THE CHAINS A BLEND OF THE EDGES ASKED TAKES on `body`, reaching along tangent edges as `chain` says: each a contour
/// of the kernel's maker, its edges in order - the edges asked among them, each sharp one added once. The one door of
/// the edges a blend takes, read by the question of the chain and the rule of a stop. Defined in `blend_stop.cpp`.
std::vector<std::vector<TopoDS_Edge>> qym_chains_of(const QymShape& body, const BlendEdges& found,
                                                    const QymShapeAncestors& e2f, QymChainReach chain);

/// THE RULE OF A STOP INSIDE A TANGENT CHAIN FOR THE EXACT CONSTRUCTION OF THE LIMIT: where the edges asked end inside
/// the chain they run on into, the angle between the faces of the whole chain, read at stations along each edge, stays
/// one within `tol::TANGENT`, or that construction is not built (`BlendNotBuilt`) - its
/// prisms cut an end square at one angle. The kernel's blend caps such an end on whatever face it ends at and is not
/// held to it. Defined in `blend_stop.cpp`.
QymStatus qym_stop_angle_held(const QymContext& cx, const QymShape& body, const BlendEdges& found,
                              const QymShapeAncestors& e2f);

/// The names of `edges`, in order.
std::vector<QymName> names_of(const QymSlice<QymName>& edges);

/// The job of a chamfer from what it is asked, its sizes checked; see `blend_chamfer.cpp`.
QymStatus chamfer_job(const QymContext* cx, const QymChamferAsk* ask, std::optional<BlendJob>& job);

/// The reference and the angle of each size of a chamfer checked before it is built, and its reach
/// (blend_chamfer.cpp).
QymStatus chamfer_laid(const QymShape& body, const BlendEdges& found, const QymShapeAncestors& e2f, BlendJob& job);

}  // namespace qym_blend
