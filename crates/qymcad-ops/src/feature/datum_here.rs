//! A DATUM GIVEN BY NUMBERS WHERE IT STANDS: the answer "a plane here" to a datum whose support is gone, and the frozen
//! axis of a reference in context - the plane, the axis or the point laid outright (`Manual`) at the place the last
//! rebuild gave it, in the frame of its part, so it stands there whatever its support was. The one job owned here: the
//! shape of a datum by numbers at a place.

use qymcad_doc::{
    AnyId, AxisDef, DatumRec, DocView, Id, Node, PlaneDef, PointDef, Refusal, RefusalPlace, Value, XyzValues,
};
use qymcad_math::{Placement, Point3, Vec3};
use qymcad_phrase::{Phrase, key};

use crate::{ChangeDatum, DatumAt, DatumShape, DerivedFacts, PlacedPlane, PlaneShape};

/// The numbers of a point or a direction, written outright.
fn xyz(at: Vec3) -> XyzValues {
    XyzValues { x: Value::literal(at.x), y: Value::literal(at.y), z: Value::literal(at.z) }
}

/// THE SHAPE OF A DATUM BY NUMBERS AT `at` - the one way a datum is given by numbers where it stands, for the answer to
/// a support lost, a datum made "outright" or "by hand" in the tree, and a frozen axis of a reference in context -
/// given in the frame the numbers are read in: a plane through the origin of the frame with its normal, turned so its X
/// axis is the frame's ([`qymcad_math::Frame3::turn_from_default`]), what is drawn on it staying where the
/// shifts of the plane carried it; an axis through its origin along its direction; a point at its place.
#[must_use]
pub fn manual_shape(at: DatumAt) -> DatumShape {
    match at {
        DatumAt::Plane(PlacedPlane { frame, carried }) => DatumShape::Plane(PlaneShape {
            def: PlaneDef::Manual { origin: frame.origin, normal: frame.normal(), carried },
            turn: Value::literal(frame.turn_from_default().to_degrees()),
        }),
        DatumAt::Axis(line) => DatumShape::Axis(AxisDef::Manual {
            origin: Box::new(xyz(line.origin - Point3::ORIGIN)),
            direction: Box::new(xyz(line.direction.get())),
        }),
        DatumAt::Point(point) => DatumShape::Point(PointDef::Manual { at: xyz(point - Point3::ORIGIN) }),
    }
}

/// Where a datum stands, moved by `by`: from the world into the frame of its part.
fn moved(at: DatumAt, by: Placement) -> DatumAt {
    match at {
        DatumAt::Plane(plane) => DatumAt::Plane(plane.moved(by)),
        DatumAt::Axis(line) => DatumAt::Axis(line.moved(by)),
        DatumAt::Point(point) => DatumAt::Point(by.point(point)),
    }
}

/// THE DATUM OF `node` GIVEN BY NUMBERS WHERE IT STANDS NOW: the change of its datum to the place the last rebuild gave
/// it ([`DerivedFacts::datum_at`]), in the frame of its part - the request a datum whose support is gone is laid by
/// when the person answers "a plane here", run as any change of a datum ([`crate::FeatureOp::ChangeDatum`]).
///
/// # Errors
///
/// The node gone or holding no datum, or the datum never placed: no place to fix it at.
pub fn datum_where_it_stands(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    node: Id<Node>,
) -> Result<ChangeDatum, Refusal> {
    let held = view.node(node).ok_or_else(|| Refusal::gone(AnyId::Node(node)))?;
    let datum = DatumRec::held_by(&held.kind).ok_or_else(|| Refusal::gone(AnyId::Node(node)))?;
    let at = facts
        .datum_at(datum.id())
        .ok_or_else(|| Refusal::said(Phrase::new(key!("datum-here-never-placed")), RefusalPlace::Record(datum.id())))?;
    let part = crate::seen_world(view, facts, AnyId::Component(held.part))?;
    Ok(ChangeDatum { node, shape: manual_shape(moved(at, part.inverse())) })
}
