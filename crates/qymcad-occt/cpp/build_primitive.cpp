// THE TOOLS FROM NUMBERS: a primitive placed in the world, and the drill of holes at their sites fused into one tool.
// Each builds ONLY the tool; the boolean with the body is the separate call `qym_build_boolean`, so the door measures
// the tool's volume for the intent check. The roles of the faces come from the geometry the recipe built, never from
// the order of a walk: a primitive used as a boolean tool keeps them, and the wall of a hole is what a fillet, a
// sketch and a coaxial mate are put on.

#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepGProp.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakeCone.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <BRepPrimAPI_MakeSphere.hxx>
#include <BRepPrimAPI_MakeTorus.hxx>
#include <GProp_GProps.hxx>
#include <GeomAbs_SurfaceType.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>
#include <algorithm>

#include "common.hpp"
#include <NCollection_List.hxx>
#include <TopoDS_Shape.hxx>
#include "collections.hpp"

namespace {

/// How deep a through hole reaches past the far side of its body: 1 % of the body's depth along the drill, at least
/// 0.05 mm, so the bottom of the drill never stands on a face of the body.
constexpr double QYM_PAST_SHARE = 0.01;
constexpr double QYM_PAST_LEAST = 0.05;

/// The centre of a face.
gp_Pnt centre_of(const TopoDS_Face& f) {
    GProp_GProps props;
    BRepGProp::SurfaceProperties(f, props);
    return props.CentreOfMass();
}

/// THE ROLES OF A PRIMITIVE'S FACES in its own frame: a plane facing along Z is a cap, the lower one the start; a plane
/// of a block facing along Y or X is the wall the request numbers (y = 0, x = X, y = Y, x = 0); any curved face is the
/// round side.
void label_primitive(QymShape& q, const QymPrimitiveShape& shape) {
    double height = 0.0;
    double wide = 0.0;
    double deep = 0.0;
    switch (shape.tag) {
        case QymPrimitiveTag::Block:
            height = shape.block.z;
            wide = shape.block.x;
            deep = shape.block.y;
            break;
        case QymPrimitiveTag::Cylinder:
            height = shape.cylinder.height;
            break;
        case QymPrimitiveTag::Cone:
            height = shape.cone.height;
            break;
        default:
            break;
    }
    for (TopExp_Explorer ex(q.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face& f = TopoDS::Face(ex.Current());
        const BRepAdaptor_Surface surf(f, false);
        if (surf.GetType() != GeomAbs_Plane) {
            q.faces.Bind(f, qym_role(QymFaceRole::Side, 0, 0));
            continue;
        }
        const gp_Pnt c = centre_of(f);
        const gp_Dir n = surf.Plane().Axis().Direction();
        if (std::abs(n.Z()) > std::max(std::abs(n.X()), std::abs(n.Y()))) {
            q.faces.Bind(f, qym_role(c.Z() < 0.5 * height ? QymFaceRole::CapStart : QymFaceRole::CapEnd, 0, 0));
        } else if (std::abs(n.Y()) > std::abs(n.X())) {
            q.faces.Bind(f, qym_role(QymFaceRole::Side, c.Y() < 0.5 * deep ? 0 : 2, 0));
        } else {
            q.faces.Bind(f, qym_role(QymFaceRole::Side, c.X() < 0.5 * wide ? 3 : 1, 0));
        }
    }
}

/// The sizes of a primitive checked before OCCT is asked, and the primitive built in its own frame.
QymStatus primitive_of(const QymPrimitiveShape& shape, TopoDS_Shape& out) {
    const char* where = "primitive";
    switch (shape.tag) {
        case QymPrimitiveTag::Block: {
            const QymBlockSize& b = shape.block;
            if (!(b.x > 0.0) || !(b.y > 0.0) || !(b.z > 0.0)) return qym_not_above_zero(QymSizeName::Length, where);
            out = BRepPrimAPI_MakeBox(b.x, b.y, b.z).Shape();
            return qym_ok();
        }
        case QymPrimitiveTag::Cylinder: {
            const QymCylinderSize& c = shape.cylinder;
            if (!(c.radius > 0.0)) return qym_not_above_zero(QymSizeName::Radius, where);
            if (!(c.height > 0.0)) return qym_not_above_zero(QymSizeName::Height, where);
            out = BRepPrimAPI_MakeCylinder(c.radius, c.height).Shape();
            return qym_ok();
        }
        case QymPrimitiveTag::Sphere:
            if (!(shape.sphere.radius > 0.0)) return qym_not_above_zero(QymSizeName::Radius, where);
            out = BRepPrimAPI_MakeSphere(shape.sphere.radius).Shape();
            return qym_ok();
        case QymPrimitiveTag::Cone: {
            const QymConeSize& c = shape.cone;
            // one radius may be zero (the apex), never both, never below
            if (c.bottom < 0.0 || c.top < 0.0 || !(std::max(c.bottom, c.top) > 0.0))
                return qym_not_above_zero(QymSizeName::Radius, where);
            if (!(c.height > 0.0)) return qym_not_above_zero(QymSizeName::Height, where);
            // two equal radii make a cylinder, which OCCT's cone refuses to be (its half-angle would be zero)
            out = c.bottom == c.top ? BRepPrimAPI_MakeCylinder(c.bottom, c.height).Shape()
                                    : BRepPrimAPI_MakeCone(c.bottom, c.top, c.height).Shape();
            return qym_ok();
        }
        case QymPrimitiveTag::Torus: {
            const QymTorusSize& t = shape.torus;
            if (!(t.ring > 0.0) || !(t.tube > 0.0)) return qym_not_above_zero(QymSizeName::Radius, where);
            if (t.tube >= t.ring)
                return qym_refuse(QymReason::TorusThroughItself, where, "the tube is not thinner than the ring");
            out = BRepPrimAPI_MakeTorus(t.ring, t.tube).Shape();
            return qym_ok();
        }
    }
    return qym_fault(where, "unknown primitive");
}

}  // namespace

extern "C" QymStatus qym_build_primitive(const QymContext* cx, const QymPrimitiveAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("primitive", [&]() -> QymStatus {
        const QymStatus need =
            qym_need("primitive", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        TopoDS_Shape local;
        const QymStatus made = primitive_of(ask->shape, local);
        if (!qym_is_ok(made)) return made;
        gp_Trsf place;
        if (!qym_trsf(ask->placement, place)) return qym_fault("primitive", "the placement spans no volume");
        // the roles are told in the primitive's own frame, then carried to where it stands through the placing
        const std::unique_ptr<QymShape> own =
            qym_born(local, [&](QymShape& q, QymCounters&) { label_primitive(q, ask->shape); });
        if (!own) return qym_fault("primitive", "the primitive was not built");
        BRepBuilderAPI_Transform placing(own->shape, place, true);
        if (!placing.IsDone()) return qym_fault("primitive/place", "the primitive could not be placed");
        QymBuilderHistory history(placing);
        QymResultSpec spec;
        spec.operands.push_back(QymOperand{own.get(), QymCarry::Everything, "primitive"});
        return qym_hand_out(qym_result(history, placing.Shape(), spec), out, "primitive/result");
    });
}

// --- the drill of holes ----------------------------------------------------------------------------------------------

namespace {

/// One drill as built at a site: where it starts, which way it runs, and the sizes its faces are told by.
struct Drill {
    gp_Ax2 at;
    double radius;
    double depth;
    QymRecessTag recess;
    double recess_depth;
};

/// THE DRILL AT ONE SITE: the bore, plus a counterbore cylinder or a countersink cone fused on at its top, along the
/// drill from the site into the body.
QymStatus drill_shape(const QymContext& cx, const Drill& d, const QymRecess& recess, TopoDS_Shape& out) {
    out = BRepPrimAPI_MakeCylinder(d.at, d.radius, d.depth).Shape();
    TopoDS_Shape step;
    if (recess.tag == QymRecessTag::Counterbore)
        step = BRepPrimAPI_MakeCylinder(d.at, 0.5 * recess.counterbore.diameter, recess.counterbore.depth).Shape();
    else if (recess.tag == QymRecessTag::Countersink)
        step =
            BRepPrimAPI_MakeCone(d.at, 0.5 * recess.countersink.diameter, d.radius, recess.countersink.depth).Shape();
    if (step.IsNull()) return qym_ok();
    BRepAlgoAPI_Fuse fuse;
    if (!qym_boolean(fuse, cx, out, step, QymGaps::Kept))
        return qym_fault("hole/drill", "the recess did not fuse with the bore");
    out = fuse.Shape();
    return qym_ok();
}

/// THE WHOLE DRILL IS LABELLED, NOT JUST ITS BORE: the bore of the hole's diameter is `Hole`, the other faces
/// `HoleTool` by their surface - the wall and the floor of a counterbore, the cone of a countersink, the floor at the
/// bottom of a blind hole (`PointCone`, the face at the bottom of the drill). Labelling the bore alone left one
/// unlabelled face per hole in the solid, which patterns then multiplied. The plane at the site, which the cut takes
/// away with the face it stands on, is left to the walk.
void label_drill(const QymContext& cx, QymShape& q, const Drill& d, uint32_t site) {
    const auto tool = [&](QymDrillSurface s) {
        return qym_role(QymFaceRole::HoleTool, site, static_cast<uint32_t>(s));
    };
    for (TopExp_Explorer ex(q.shape, TopAbs_FACE); ex.More(); ex.Next()) {
        const TopoDS_Face& f = TopoDS::Face(ex.Current());
        const BRepAdaptor_Surface surf(f, false);
        switch (surf.GetType()) {
            case GeomAbs_Cylinder:
                q.faces.Bind(f, std::abs(surf.Cylinder().Radius() - d.radius) <= cx.tolerances.same_point
                                    ? qym_role(QymFaceRole::Hole, site, 0)
                                    : tool(QymDrillSurface::RecessWall));
                break;
            case GeomAbs_Cone:
                q.faces.Bind(f, tool(QymDrillSurface::SinkCone));
                break;
            case GeomAbs_Plane: {
                const double down = gp_Vec(d.at.Location(), centre_of(f)).Dot(gp_Vec(d.at.Direction()));
                if (std::abs(down) <= cx.tolerances.same_point) break;
                const bool floor_of_recess = d.recess == QymRecessTag::Counterbore &&
                                             std::abs(down - d.recess_depth) <= cx.tolerances.same_point;
                q.faces.Bind(f, tool(floor_of_recess ? QymDrillSurface::RecessFloor : QymDrillSurface::PointCone));
                break;
            }
            default:
                break;
        }
    }
}

/// How deep the drill at `at` goes: the blind depth, or past the far side of the body along the drill.
QymStatus depth_at(const QymContext& cx, const QymHoleAsk& ask, const gp_Ax2& at, double& depth) {
    if (ask.tool.depth.tag == QymHoleDepthTag::Blind) {
        depth = ask.tool.depth.blind.depth;
        return qym_ok();
    }
    if (ask.tool.depth.tag != QymHoleDepthTag::ThroughAll) return qym_fault("hole", "unknown depth");
    QymBoundsOut box{};
    const QymBoundsAsk bask{ask.against, QymBoxMethod::Exact};
    if (!qym_is_ok(qym_ask_bounds(&cx, &bask, &box)) || box.state != QymBoxState::Spanned)
        return qym_refuse(QymReason::EmptyResult, "hole/depth", "the body to drill through holds nothing");
    double near = 1e300;
    double far = -1e300;
    for (int k = 0; k < 8; ++k) {
        const gp_Pnt c((k & 1) ? box.max.x : box.min.x, (k & 2) ? box.max.y : box.min.y,
                       (k & 4) ? box.max.z : box.min.z);
        const double d = gp_Vec(at.Location(), c).Dot(gp_Vec(at.Direction()));
        near = std::min(near, d);
        far = std::max(far, d);
    }
    depth = std::max(far, 0.0) + std::max((far - near) * QYM_PAST_SHARE, QYM_PAST_LEAST);
    return qym_ok();
}

/// The sizes of a hole checked before OCCT is asked.
QymStatus hole_sizes(const QymHoleTool& tool) {
    if (!(tool.diameter > 0.0)) return qym_not_above_zero(QymSizeName::Diameter, "hole");
    if (tool.depth.tag == QymHoleDepthTag::Blind && !(tool.depth.blind.depth > 0.0))
        return qym_not_above_zero(QymSizeName::Depth, "hole");
    if (tool.recess.tag == QymRecessTag::Plain) return qym_ok();
    if (tool.recess.tag != QymRecessTag::Counterbore && tool.recess.tag != QymRecessTag::Countersink)
        return qym_fault("hole", "unknown recess");
    const QymRecessSize& r =
        tool.recess.tag == QymRecessTag::Counterbore ? tool.recess.counterbore : tool.recess.countersink;
    if (!(r.diameter > tool.diameter)) {
        QymReasonFacts facts = qym_facts();
        facts.recess_not_wider.recess = r.diameter;
        facts.recess_not_wider.hole = tool.diameter;
        return qym_refuse_with(QymReason::RecessNotWider, facts, "hole", "the recess is not wider than the hole");
    }
    if (!(r.depth > 0.0)) return qym_not_above_zero(QymSizeName::Depth, "hole");
    return qym_ok();
}

}  // namespace

extern "C" QymStatus qym_build_hole_tool(const QymContext* cx, const QymHoleAsk* ask, QymShape** out) noexcept {
    if (out != nullptr) *out = nullptr;
    return qym_guarded("hole", [&]() -> QymStatus {
        const QymStatus need = qym_need("hole", {{"null context", cx}, {"null request", ask}, {"null output", out}});
        if (!qym_is_ok(need)) return need;
        if (!qym_alive(ask->against)) return qym_not_held(QymInput::Source, "hole");
        if (!qym_slice_ok(ask->sites)) return qym_fault("hole", "null site list");
        if (ask->sites.len == 0) return qym_nothing_named(QymNamed::Sites, "hole");
        const QymStatus sized = hole_sizes(ask->tool);
        if (!qym_is_ok(sized)) return sized;
        const QymRecess& recess = ask->tool.recess;
        const double recess_depth = recess.tag == QymRecessTag::Counterbore   ? recess.counterbore.depth
                                    : recess.tag == QymRecessTag::Countersink ? recess.countersink.depth
                                                                              : 0.0;
        // every site drilled with a drill of its own, labelled by its site; then all fused into one tool, so the body
        // takes ONE cut
        std::vector<std::unique_ptr<QymShape>> drills;
        uint32_t site = 0;
        for (const QymFrame3& frame : qym_items(ask->sites)) {
            gp_Ax3 face;
            if (!qym_ax3(frame, face)) return qym_fault("hole/site", "a site frame has no axes");
            // the seam of the drill opposite the site's X axis, where the released program had it: its drill was
            // built about -Z at the origin, OCCT turning the X axis of that frame to -X, and placed by the site's
            // frame. A rim picked at +X, where a seam along +X would end, then hits the circle and not the seam
            const gp_Ax2 at(face.Location(), face.Direction().Reversed(), face.XDirection().Reversed());
            Drill d{at, 0.5 * ask->tool.diameter, 0.0, recess.tag, recess_depth};
            const QymStatus deep = depth_at(*cx, *ask, at, d.depth);
            if (!qym_is_ok(deep)) return deep;
            TopoDS_Shape shape;
            const QymStatus built = drill_shape(*cx, d, recess, shape);
            if (!qym_is_ok(built)) return built;
            drills.push_back(qym_born(shape, [&](QymShape& q, QymCounters&) { label_drill(*cx, q, d, site); }));
            if (!drills.back()) return qym_fault("hole/drill", "a drill was not built");
            ++site;
        }
        if (drills.size() == 1) return qym_hand_out(std::move(drills.front()), out, "hole/result");
        QymShapeList args;
        QymShapeList tools;
        for (const auto& d : drills) (args.IsEmpty() ? args : tools).Append(d->shape);
        BRepAlgoAPI_Fuse fuse;
        if (!qym_boolean_many(fuse, *cx, args, tools, QymGaps::Kept))
            return qym_fault("hole/fuse", "the drills did not fuse");
        QymBuilderHistory history(fuse);
        QymResultSpec spec;
        for (const auto& d : drills)
            spec.operands.push_back(
                QymOperand{d.get(), spec.operands.empty() ? QymCarry::Everything : QymCarry::RecipeOnly, "hole/drill"});
        return qym_hand_out(qym_result(history, fuse.Shape(), spec), out, "hole/result");
    });
}
