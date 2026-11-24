// THE SIZES OF A CHAMFER ON ITS EDGES: each edge added at its own size - a set's, or the chamfer's - with its
// reference face; one size a contour of the kernel; the reference and the angle of each size checked before it is
// built, and its reach.
#include "blend_job.hpp"
#include "blend_tools.hpp"
#include "build.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <Precision.hxx>
#include <TopoDS.hxx>

#include <algorithm>
#include <cmath>
#include <optional>
#include <vector>

namespace qym_blend {

/// Whether two lengths of a chamfer are one, within the kernel's confusion.
bool same_length(double a, double b) {
    return std::abs(a - b) <= Precision::Confusion();
}

/// Whether two sizes of a chamfer are one: of one form, with the same legs, angle and reference.
bool same_size(const QymChamferSize& a, const QymChamferSize& b) {
    if (a.tag != b.tag) return false;
    const auto same_from = [](const QymReferenceFace& p, const QymReferenceFace& q) {
        return p.tag == q.tag && (p.tag != QymReferenceFaceTag::Face || p.face.face.bits == q.face.face.bits);
    };
    switch (a.tag) {
        case QymChamferSizeTag::Equal: return same_length(a.equal.leg, b.equal.leg);
        case QymChamferSizeTag::TwoLegs:
            return same_length(a.two_legs.first, b.two_legs.first) &&
                   same_length(a.two_legs.second, b.two_legs.second) && same_from(a.two_legs.from, b.two_legs.from);
        case QymChamferSizeTag::LegAndAngle:
            return same_length(a.leg_and_angle.leg, b.leg_and_angle.leg) &&
                   std::abs(a.leg_and_angle.angle - b.leg_and_angle.angle) <= Precision::Angular() &&
                   same_from(a.leg_and_angle.from, b.leg_and_angle.from);
    }
    return false;
}

/// Whether every contour of `mk` holds the edges asked of one size: the kernel joins edges tangent to one another
/// into one contour and bevels it at the size of the edge added first (measured: a line, an arc and a line, legs 1
/// and 2, 33.67 mm^3 added one way and 133.61 the other).
bool one_size_a_contour(const BRepFilletAPI_MakeChamfer& mk, const BlendJob& job, const BlendEdges& found) {
    if (job.chamfer_own.empty()) return true;
    for (int ic = 1; ic <= mk.NbContours(); ++ic) {
        const QymChamferSize* first = nullptr;
        for (int ie = 1; ie <= mk.NbEdges(ic); ++ie) {
            const TopoDS_Edge& edge = mk.Edge(ic, ie);
            for (const AskedEdge& one : found.edges) {
                if (!one.edge.IsSame(edge)) continue;
                const QymChamferSize& size = chamfer_of(job, one.name);
                if (first == nullptr) first = &size;
                else if (!same_size(*first, size)) return false;
            }
        }
    }
    return true;
}

/// The edges asked added to a chamfer. The reference face of an edge - the face its first leg lies on, the face its
/// angle is measured from - is the face of its pair the side asked names ([`qym_reference_pair`]: by the axes, or by
/// the walk for a chamfer of a released file), and the face named where it is one of the two (otherwise the first),
/// the other face of the pair for an edge turned. The edges that can carry a blend only; their count.
size_t add_chamfer_edges(BRepFilletAPI_MakeChamfer& mk, const QymShape& body, const BlendJob& job,
                         const BlendEdges& found, const QymShapeAncestors& e2f) {
    size_t added = 0;
    QymShapeSet seen;
    for (const AskedEdge& one : found.edges) {
        if (!seen.Add(one.edge) || !qym_bladeable(one.edge, e2f)) continue;
        // the size of the edge: its own, or the chamfer's
        const QymChamferSize& size = chamfer_of(job, one.name);
        const QymReferenceFace* from = reference_of(size);
        std::vector<TopoDS_Face> named;
        if (from != nullptr && from->tag == QymReferenceFaceTag::Face) named = faces_named(body, from->face.face);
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
        // an edge turned lays its first leg on the other face, whatever chose the face above
        reference = qym_turned(faces, reference, turn_of(job, one.name));
        if (size.tag == QymChamferSizeTag::TwoLegs)
            mk.Add(size.two_legs.first, size.two_legs.second, one.edge, reference);
        else
            mk.AddDA(size.leg_and_angle.leg, size.leg_and_angle.angle, one.edge, reference);
        ++added;
    }
    return added;
}

/// THE REFERENCE AND THE ANGLE OF A BEVEL CHECKED BEFORE IT IS BUILT, and its reach. A face named as the reference that
/// borders none of the edges asked is refused `ChamferReferenceApart`: the kernel lays such a bevel by the axes and
/// says nothing. A leg and an angle reach the other face of each edge by the second leg ([`qym_second_leg`]) of the
/// angle between its faces at its middle; the largest is the reach of the bevel, and an angle at or past that between
/// the faces of an edge is refused `ChamferAngleOpen` - the bevel there runs off into the air.
QymStatus chamfer_laid(const QymShape& body, const BlendEdges& found, const QymShapeAncestors& e2f, BlendJob& job) {
    if (job.chamfer == nullptr) return qym_ok();
    // each size, once, checked over the edges that take it: a face named borders one of them, the chamfer's size and
    // a set's alike
    std::vector<const QymChamferSize*> sizes{job.chamfer};
    for (const auto& own : job.chamfer_own) {
        bool seen = false;
        for (const QymChamferSize* size : sizes) seen = seen || same_size(*size, own.second);
        if (!seen) sizes.push_back(&own.second);
    }
    for (const QymChamferSize* size : sizes) {
        const QymReferenceFace* from = reference_of(*size);
        if (from == nullptr || from->tag != QymReferenceFaceTag::Face) continue;
        const std::vector<TopoDS_Face> named = faces_named(body, from->face.face);
        bool borders = false;
        bool takes = false;
        for (const AskedEdge& one : found.edges) {
            if (!e2f.Contains(one.edge) || !same_size(chamfer_of(job, one.name), *size)) continue;
            takes = true;
            for (QymShapeList::Iterator it(e2f.FindFromKey(one.edge)); it.More(); it.Next())
                for (const TopoDS_Face& face : named) borders = borders || it.Value().IsSame(face);
        }
        if (takes && !borders) {
            QymReasonFacts facts = qym_facts();
            facts.chamfer_reference_apart.face = from->face.face;
            return qym_refuse_with(QymReason::ChamferReferenceApart, facts, "chamfer/reference",
                                   "the reference face borders none of the edges asked");
        }
    }
    for (const AskedEdge& one : found.edges) {
        const QymChamferSize& size = chamfer_of(job, one.name);
        if (size.tag != QymChamferSizeTag::LegAndAngle) continue;
        const QymLegAndAngle& asked = size.leg_and_angle;
        if (!qym_bladeable(one.edge, e2f)) continue;
        const QymShapeList& faces = e2f.FindFromKey(one.edge);
        const BRepAdaptor_Curve curve(one.edge);
        const double middle = 0.5 * (curve.FirstParameter() + curve.LastParameter());
        const std::optional<double> apart =
            qym_faces_apart(one.edge, TopoDS::Face(faces.First()), TopoDS::Face(faces.Last()), middle);
        if (!apart) continue;
        const std::optional<double> second = qym_second_leg(asked.leg, asked.angle, *apart);
        if (!second) {
            QymReasonFacts facts = qym_facts();
            facts.chamfer_angle_open.angle = asked.angle;
            facts.chamfer_angle_open.most = *apart;
            return qym_refuse_with(QymReason::ChamferAngleOpen, facts, "chamfer/angle",
                                   "the angle runs the bevel past the other face of an edge");
        }
        job.reach = std::max(job.reach, *second);
    }
    return qym_ok();
}

}  // namespace qym_blend
