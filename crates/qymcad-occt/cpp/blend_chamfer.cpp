// THE SIZES OF A CHAMFER ON ITS EDGES: each edge added at its own size - a set's, or the chamfer's - with its
// reference face; one size a contour of the kernel; the reference and the angle of each size checked before it is
// built, and its reach.
#include "blend_job.hpp"
#include "blend_tools.hpp"
#include "build.hpp"

#include <BRepAdaptor_Curve.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <GCPnts_AbscissaPoint.hxx>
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

/// THE JOB OF A CHAMFER from what it is asked, past the checks of its pointers: each size - the chamfer's and the
/// sets' - above zero and of a known form, its reference face found, an edge given one size of its own at most, the
/// reach the largest leg. The one reading of the ask of the build of a chamfer and the question of its legs.
QymStatus chamfer_job(const QymContext* cx, const QymChamferAsk* ask, std::optional<BlendJob>& job) {
    if (!qym_slice_ok(ask->own)) return qym_fault("chamfer", "a list of sizes with items behind a null pointer");
    if (!qym_slice_ok(ask->turned)) return qym_fault("chamfer", "a list of edges turned behind a null pointer");
    double reach = 0.0;
    // each size, the chamfer's and the sets', above zero and of a known form, its reference face found; the reach
    // the largest leg of them
    const auto checked = [&](const QymChamferSize& size) -> QymStatus {
        const QymStatus sound = qym_chamfer_size_sound(size, "chamfer");
        if (!qym_is_ok(sound)) return sound;
        switch (size.tag) {
            case QymChamferSizeTag::Equal: reach = std::max(reach, size.equal.leg); break;
            case QymChamferSizeTag::TwoLegs:
                reach = std::max({reach, size.two_legs.first, size.two_legs.second});
                break;
            // the second leg each edge's faces make of the angle is added to the reach where they are found
            case QymChamferSizeTag::LegAndAngle: reach = std::max(reach, size.leg_and_angle.leg); break;
        }
        const QymReferenceFace* from = reference_of(size);
        if (from != nullptr && from->tag == QymReferenceFaceTag::Face) {
            const QymByName by = qym_find_by_name(*ask->source, TopAbs_FACE, from->face.face);
            if (by.found.empty()) return qym_names_lost(QymReason::FacesNotFound, by.lost, "chamfer/reference");
        }
        return qym_ok();
    };
    const QymStatus sized = checked(ask->size);
    if (!qym_is_ok(sized)) return sized;
    std::map<uint64_t, QymChamferSize> own;
    for (const QymEdgeChamferRow& row : qym_items(ask->own)) {
        const QymStatus one = checked(row.size);
        if (!qym_is_ok(one)) return one;
        if (!own.emplace(row.edge.bits, row.size).second)
            return qym_fault("chamfer", "an edge given two sizes of its own");
    }
    if (!chain_known(ask->chain)) return qym_fault("chamfer", "a reach along tangent edges of no known form");
    if (!overflow_known(ask->overflow)) return qym_fault("chamfer", "a way of running off a face of no known form");
    if (!(ask->setback >= 0.0) || !std::isfinite(ask->setback))
        return qym_fault("chamfer", "a corner setback below zero or not a number");
    job.emplace(BlendJob{cx, BlendForm::Chamfer, nullptr, &ask->size, names_of(ask->edges), reach,
                         QymEdgeScope::TheseEdges, "chamfer", {}, ask->chain, ask->setback,
                         QymFilletSection::Circular, 0.0, std::move(own), {}});
    for (const QymName& name : qym_items(ask->turned)) job->turned.insert(name.bits);
    job->overflow = ask->overflow;
    return qym_ok();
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
        // the face named, then an edge turned on the other face, whatever chose the face above
        reference = qym_first_leg(faces, reference, named, turn_of(job, one.name));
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

using namespace qym_blend;

// THE FACE THE FIRST LEG OF EACH EDGE OF A CHAMFER LIES ON: `qym_ask_chamfer_legs`. The chamfer asked is read as its
// build reads it (`chamfer_job`) and each edge it bevels by two legs or a leg and an angle takes its face by the one
// choice of the build (`qym_first_leg`, from the side asked by the axes on the body as handed); the row says the middle
// of the edge and the direction from there into that face. A symmetric edge has no first leg and no row. What the tool
// marks before Enter on the face each first leg goes on.
extern "C" QymStatus qym_ask_chamfer_legs(const QymContext* cx, const QymChamferAsk* ask, QymRows** rows) noexcept {
    return qym_guarded("ask/chamfer-legs", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("ask/chamfer-legs", {{"null context", cx}, {"null request", ask}, {"null rows", rows}});
        if (!qym_is_ok(need)) return need;
        *rows = nullptr;
        if (!qym_alive(ask->source)) return qym_not_held(QymInput::Asked, "ask/chamfer-legs");
        if (!qym_slice_ok(ask->edges))
            return qym_fault("ask/chamfer-legs", "a list of edges with items behind a null pointer");
        std::optional<BlendJob> job;
        const QymStatus made = chamfer_job(cx, ask, job);
        if (!qym_is_ok(made)) return made;
        const QymShape& body = *ask->source;
        const BlendEdges found = edges_named(body, job->names);
        const QymShapeAncestors e2f = faces_of_edges(body.shape);
        QymShapeSet seen;
        std::vector<QymLegRow> out;
        for (const AskedEdge& one : found.edges) {
            if (!seen.Add(one.edge) || !qym_bladeable(one.edge, e2f)) continue;
            const QymReferenceFace* from = reference_of(chamfer_of(*job, one.name));
            if (from == nullptr) continue;
            std::vector<TopoDS_Face> named;
            if (from->tag == QymReferenceFaceTag::Face) named = faces_named(body, from->face.face);
            const QymShapeList& faces = e2f.FindFromKey(one.edge);
            const TopoDS_Face first =
                qym_first_leg(faces, qym_reference_pair(faces, from->tag).first, named, turn_of(*job, one.name));
            const BRepAdaptor_Curve curve(one.edge);
            const double t = qym_half_length_parameter(one.edge);
            gp_Pnt mid;
            gp_Vec d1;
            curve.D1(t, mid, d1);
            gp_Dir n;
            gp_Vec into;
            if (d1.Magnitude() <= gp::Resolution() || !qym_normal_at(one.edge, first, t, mid, n)) continue;
            if (!qym_into_face(first, gp_Vec(n), gp_Dir(d1), mid, GCPnts_AbscissaPoint::Length(curve), into)) continue;
            const QymLabel* label = body.faces.Seek(first);
            out.push_back(QymLegRow{qym_point_of(mid), qym_vec_of(into), qym_vec_of(d1.Normalized()), one.name,
                                    label != nullptr ? *label : QymLabel{}});
        }
        return qym_hand_out(qym_rows_of(std::move(out)), rows, "ask/chamfer-legs");
    });
}
