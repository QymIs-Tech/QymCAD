// THE EDGES OF A FILLET ADDED TO THE KERNEL'S ROUNDING: each edge asked at the size of the request - one radius, a
// radius of its own, radii at vertices laid after, a chord or a run-out laid after, or two legs with the first on the
// face the side asked names. The one job owned here: `add_fillet_edges`, for the build and the edges tried alone.

#include "blend_job.hpp"
#include "common.hpp"

#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRep_Tool.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>

#include <cmath>
#include <optional>

namespace qym_blend {

namespace {


/// The legs of a rounding by a chord turned about its middle.
struct Legs {
    double first;
    double second;
};

/// THE LEGS OF A CHORD `width` WIDE TURNED BY `tilt` across `edge` between the face `first` and the face `other`: with
/// `a` the angle between the faces at the middle of the edge, the chord stands opposite `a` in the triangle the edge
/// and the two lines of contact make; the angle at each line of contact, (pi - a) / 2 evenly, grows by the tilt at
/// the line on the other face and shrinks by it on `first`, so by the law of sines the leg on `first` is width
/// sin((pi - a) / 2 + tilt) / sin a and the other width sin((pi - a) / 2 - tilt) / sin a. None where the faces have no
/// normal at the middle, meet smoothly (`QYM_SMOOTH_COSINE`, as the chord's own law judges them), or the tilt leaves a
/// leg of nothing.
std::optional<Legs> tilted_legs(const TopoDS_Edge& edge, const TopoDS_Face& first, const TopoDS_Face& other,
                                const QymTiltedChord& chord) {
    double from = 0.0;
    double to = 0.0;
    BRep_Tool::Range(edge, from, to);
    const std::optional<double> apart = qym_faces_apart(edge, first, other, 0.5 * (from + to));
    if (!apart) return std::nullopt;
    if (std::cos(*apart) > QYM_SMOOTH_COSINE) return std::nullopt;
    // the angle between the faces is what the normals out of them leave of a half turn
    const double across = std::sin(M_PI - *apart);
    const double even = 0.5 * *apart;
    const Legs legs{chord.width * std::sin(even + chord.tilt) / across,
                    chord.width * std::sin(even - chord.tilt) / across};
    if (!(legs.first > 0.0) || !(legs.second > 0.0)) return std::nullopt;
    return legs;
}

/// The radius `radii` give the edge asked by `name`: its row's, or the fallback where no row names it.
double radius_of(const QymEdgeRadii& radii, QymName name) {
    for (const QymEdgeRadiusRow& row : qym_items(radii.at))
        if (row.edge.bits == name.bits) return row.radius;
    return radii.fallback;
}

/// The two faces of `edge`, the first the one the side asked names, and the other; the other null where the edge has
/// one face.
struct Pair {
    TopoDS_Face first;
    TopoDS_Face other;
};

/// The faces of the edge `one` for the chord turned of `job`.
Pair pair_of(const QymShape& body, const BlendJob& job, const AskedEdge& one, const QymShapeAncestors& e2f) {
    const QymShapeList& faces = e2f.FindFromKey(one.edge);
    Pair pair{first_leg_face(body, job, job.radius->tilted_chord.from, one, faces), TopoDS_Face()};
    for (const TopoDS_Shape& face : faces)
        if (!face.IsSame(pair.first)) pair.other = TopoDS::Face(face);
    return pair;
}

/// The legs of the chord turned of `job` on the edge `one`; none where they cannot be laid.
std::optional<Legs> legs_on(const QymShape& body, const BlendJob& job, const AskedEdge& one,
                            const QymShapeAncestors& e2f) {
    const Pair pair = pair_of(body, job, one, e2f);
    if (pair.other.IsNull()) return std::nullopt;
    return tilted_legs(one.edge, pair.first, pair.other, job.radius->tilted_chord);
}

}  // namespace

bool tilt_fits(const QymShape& body, const BlendJob& job, const BlendEdges& found, const QymShapeAncestors& e2f) {
    for (const AskedEdge& one : found.edges)
        if (qym_bladeable(one.edge, e2f) && !legs_on(body, job, one, e2f)) return false;
    return true;
}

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
        } else if (radius.tag == QymFilletRadiusTag::TiltedChord) {
            // the legs found from the angle between the faces of this edge, the first on the face the side asked
            // names; every edge was judged to take them before the build (`tilt_fits`)
            const std::optional<Legs> legs = legs_on(body, job, one, e2f);
            if (!legs) continue;
            mk.AddLegs(legs->first, legs->second, one.edge, pair_of(body, job, one, e2f).first);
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
