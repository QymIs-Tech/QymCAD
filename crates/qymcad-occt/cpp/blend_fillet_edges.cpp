// THE EDGES OF A FILLET ADDED TO THE KERNEL'S ROUNDING: each edge asked at the size of the request - one radius, a
// radius of its own, radii at vertices laid after, a chord or a run-out laid after, or two legs with the first on the
// face the side asked names. The one job owned here: `add_fillet_edges`, for the build and the edges tried alone.

#include "blend_job.hpp"
#include "common.hpp"

#include <BRepFilletAPI_MakeFillet.hxx>
#include <TopoDS_Face.hxx>

namespace qym_blend {

namespace {

/// The radius `radii` give the edge asked by `name`: its row's, or the fallback where no row names it.
double radius_of(const QymEdgeRadii& radii, QymName name) {
    for (const QymEdgeRadiusRow& row : qym_items(radii.at))
        if (row.edge.bits == name.bits) return row.radius;
    return radii.fallback;
}

}  // namespace

/// The edges asked added to a fillet: a constant radius, a radius per edge by its name, radii at vertices laid along
/// each edge of its contour (`qym_varied_rounding`), or, by a chord, no radius - its law is laid on the contour after
/// (`qym_chord_rounding`). The radius is set at a vertex rather than at the ends of an
/// edge: a set of edges has no direction, and neighbours meeting at one vertex then meet at one radius. The edges that
/// can carry a blend only; their count.
size_t add_fillet_edges(BRepFilletAPI_MakeFillet& mk, const QymShape& body, const BlendJob& job,
                        const BlendEdges& found, const QymShapeAncestors& e2f) {
    const QymFilletRadius& radius = *job.radius;
    size_t added = 0;
    QymShapeSet seen;
    for (const AskedEdge& one : found.edges) {
        if (!seen.Add(one.edge) || !qym_bladeable(one.edge, e2f)) continue;
        if (radius.tag == QymFilletRadiusTag::Constant) {
            mk.Add(radius.constant.radius, one.edge);
        } else if (radius.tag == QymFilletRadiusTag::PerEdge) {
            mk.Add(radius_of(radius.per_edge, one.name), one.edge);
        } else if (radius.tag == QymFilletRadiusTag::TwoLegs) {
            // the first leg on the face the side asked names, as a chamfer of two distances lays it
            const TopoDS_Face first =
                first_leg_face(body, job, radius.two_legs.from, one, e2f.FindFromKey(one.edge));
            mk.AddLegs(radius.two_legs.first, radius.two_legs.second, one.edge, first);
        } else if (radius.tag == QymFilletRadiusTag::Chord || radius.tag == QymFilletRadiusTag::RunOut) {
            // the law of the radius is laid on the contour after (`qym_chord_rounding`, `qym_runout_rounding`)
            mk.Add(one.edge);
        } else {
            // the radii at its vertices are laid once every edge is in its contour (`qym_varied_rounding`)
            mk.Add(radius.varied.fallback, one.edge);
        }
        ++added;
    }
    // a piece of a span whose whole edge is not found again takes no law over it: none added, the blend refused
    if (radius.tag == QymFilletRadiusTag::Varied && !qym_varied_rounding(mk, radius.varied, found, job.windows))
        return 0;
    return added;
}

}  // namespace qym_blend
