//! The behaviour of the kinds that make a solid from a profile or from nothing: prism, revolve, sweep, loft and the
//! primitives.
//!
//! Spans kept from the tool rows: a prism side up to [`LONGEST`] either way, its sign its side; a revolve up to 360
//! deg either way, its sign its way; a box side, a height and the radii of a ring 0.1 mm up, a cylinder or a sphere
//! 0.05 mm up, the base of a cone 0.01 mm up, its top from 0 (a point); a regular prism of 3 to 64 sides. A primitive of a zero size reached the kernel and came back as a
//! broken body or as "the operation failed" (measured on all six primitives), where the cause is the size typed.

use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, AxisDef, AxisRec, Combine, ContourRec, DocView, Extent, FaceRef, FeatureField, Id, LoftFeature, LoftResult,
    OffsetBase, PlaneDef, PrimitiveFeature, PrimitiveShape, PrismFeature, Refusal, RevolveAxis, RevolveFeature,
    SketchPlane, SketchRec, SweepFeature, SweepPath, Value, XyzValues,
};
use qymcad_kernel_port::Intent;
use qymcad_math::{Unit3, Vec3, tol};
use qymcad_phrase::{Phrase, key};
use qymcad_value::ZeroRule;

use super::table::{LONGEST, Number, Read, Span, Takes, angle, listed, number, offset, size};
use super::{FeatureBehaviour, Trial, combine_intent};

/// The reach of one side of a prism, either way of the normal: its sign is its side.
const REACH: Span = Span::both_ways(LONGEST);

/// The turn of a revolve, a whole turn at most either way: its sign is its way.
const TURN: Span = Span::both_ways(360.0);

/// A box side, a height, the radius of a regular prism, a ring and a tube.
const SIDE: Span = Span { min: 0.1, max: LONGEST };

/// The radius of a cylinder and of a sphere.
const ROUND: Span = Span { min: 0.05, max: LONGEST };

/// The base radius of a cone.
const CONE_BASE: Span = Span { min: 0.01, max: LONGEST };

/// The top radius of a cone: zero makes a point.
const CONE_TOP: Span = Span { min: 0.0, max: LONGEST };

/// The sides of a regular prism.
const SIDES: Span = Span { min: 3.0, max: 64.0 };

/// What a field of a prism takes, as [`PrismFeature`] declares it.
pub(super) fn prism_takes(field: FeatureField) -> Option<Takes> {
    matches!(field, FeatureField::Distance | FeatureField::SecondDistance).then_some(size(REACH))
}

/// What a field of a revolve takes.
pub(super) fn revolve_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::Angle).then_some(angle(TURN, ZeroRule::Refused))
}

/// What a field of a primitive takes whatever its shape. A radius has no spec of the kind alone: the shape narrows it
/// (a cylinder's and a sphere's from 0.05 mm, a cone's base from 0.01 mm and its top from 0, a ring's from 0.1 mm).
pub(super) fn primitive_takes(field: FeatureField) -> Option<Takes> {
    if matches!(field, FeatureField::Width | FeatureField::Depth | FeatureField::Height) {
        Some(size(SIDE))
    } else {
        (field == FeatureField::Sides).then_some(super::table::count(SIDES))
    }
}

impl FeatureBehaviour for PrismFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        match &self.extent {
            Extent::Length { value } | Extent::Symmetric { value } => {
                vec![listed(prism_takes, FeatureField::Distance, key!("f-length"), value)]
            }
            Extent::AlongFace { depth, .. } => {
                vec![listed(prism_takes, FeatureField::Distance, key!("f-length"), depth)]
            }
            Extent::TwoSides { first, second } => vec![
                listed(prism_takes, FeatureField::Distance, key!("f-length"), first),
                listed(prism_takes, FeatureField::SecondDistance, key!("f-second-side"), second),
            ],
            Extent::ThroughAll { .. }
            | Extent::ThroughAllBothSides
            | Extent::ToFace { .. }
            | Extent::ToPlane { .. } => Vec::new(),
        }
    }

    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        some_profile(read, &self.profiles, &self.faces)
    }

    fn combine(&self) -> Option<Combine> {
        Some(self.combine)
    }

    fn intent(&self) -> Option<Intent> {
        Some(combine_intent(self.combine))
    }
}

impl FeatureBehaviour for RevolveFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(revolve_takes, FeatureField::Angle, key!("f-angle"), &self.turn.angle)]
    }

    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        one_sketch(read, &self.profiles, &[]).or_else(|| match axis_against_plane(read, self) {
            AxisAgainstPlane::Square => Some(read.refuse(Phrase::new(key!("revolve-axis-square-to-plane")))),
            AxisAgainstPlane::Across | AxisAgainstPlane::Unjudged => None,
        })
    }

    /// An axis from an edge, a face or two points, and a sketch on a face, are the geometry's: the trial of the node
    /// answers whether the axis stands square to the plane (#308).
    fn trial(&self, read: &Read<'_>) -> Trial {
        match axis_against_plane(read, self) {
            AxisAgainstPlane::Unjudged => Trial::AsksGeometry,
            AxisAgainstPlane::Square | AxisAgainstPlane::Across => Trial::RecordsSuffice,
        }
    }

    fn combine(&self) -> Option<Combine> {
        Some(self.combine)
    }

    fn intent(&self) -> Option<Intent> {
        Some(combine_intent(self.combine))
    }
}

impl FeatureBehaviour for SweepFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        some_profile(read, &self.profiles, &self.faces).or_else(|| match self.path {
            SweepPath::Contour(path) => {
                let path_sketch = read.view.sketch_of(AnyId::Contour(path));
                let profile_sketch = self.profiles.first().and_then(|c| read.view.sketch_of(AnyId::Contour(*c)));
                (path_sketch.is_some() && path_sketch == profile_sketch)
                    .then(|| read.refuse(Phrase::new(key!("sweep-path-in-profile-sketch"))))
            }
            SweepPath::Edges(_) => None,
        })
    }

    /// A path of body edges is the geometry's: edges that do not run on as one chain are refused by the trial in the
    /// words of the kernel (`PathEdgesApart`), so Enter says so rather than laying a node that fails.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        match self.path {
            SweepPath::Edges(_) => Trial::AsksGeometry,
            SweepPath::Contour(_) => Trial::RecordsSuffice,
        }
    }

    fn combine(&self) -> Option<Combine> {
        Some(self.combine)
    }

    fn intent(&self) -> Option<Intent> {
        Some(combine_intent(self.combine))
    }
}

impl FeatureBehaviour for LoftFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    /// A loft runs through two sections at least, each contour of its own sketch: one section alone makes no loft, and
    /// two sections of one sketch lie on one plane. A face of a body is a section of its own.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        if self.sections.len() + self.face_sections.len() < 2 {
            return Some(read.refuse(Phrase::new(key!("loft-needs-two-sections"))));
        }
        let sketches: BTreeSet<Id<SketchRec>> =
            self.sections.iter().filter_map(|c| read.view.sketch_of(AnyId::Contour(*c))).collect();
        (sketches.len() < self.sections.len()).then(|| read.refuse(Phrase::new(key!("loft-sections-share-sketch"))))
    }

    fn combine(&self) -> Option<Combine> {
        match self.result {
            LoftResult::Solid(combine) => Some(combine),
            LoftResult::Surface => None,
        }
    }

    fn intent(&self) -> Option<Intent> {
        Some(match self.result {
            LoftResult::Solid(combine) => combine_intent(combine),
            LoftResult::Surface => Intent::ChangesFaces,
        })
    }
}

impl FeatureBehaviour for PrimitiveFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        match &self.shape {
            PrimitiveShape::Box { width, depth, height } => vec![
                listed(primitive_takes, FeatureField::Width, key!("f-length-x"), width),
                listed(primitive_takes, FeatureField::Depth, key!("f-width-y"), depth),
                listed(primitive_takes, FeatureField::Height, key!("f-height-z"), height),
            ],
            PrimitiveShape::Cylinder { radius, height } => vec![
                number(FeatureField::Radius, key!("f-radius"), size(ROUND), radius),
                listed(primitive_takes, FeatureField::Height, key!("f-height"), height),
            ],
            PrimitiveShape::Sphere { radius } => {
                vec![number(FeatureField::Radius, key!("f-radius"), size(ROUND), radius)]
            }
            PrimitiveShape::Cone { radius, top_radius, height } => vec![
                number(FeatureField::Radius, key!("f-radius-bottom"), size(CONE_BASE), radius),
                number(FeatureField::SecondRadius, key!("f-radius-top"), offset(CONE_TOP), top_radius),
                listed(primitive_takes, FeatureField::Height, key!("f-height"), height),
            ],
            PrimitiveShape::Torus { radius, tube_radius } => vec![
                number(FeatureField::Radius, key!("f-ring-r"), size(SIDE), radius),
                number(FeatureField::SecondRadius, key!("f-tube-r"), size(SIDE), tube_radius),
            ],
            PrimitiveShape::Prism { radius, sides, height } => vec![
                number(FeatureField::Radius, key!("f-radius-circ"), size(SIDE), radius),
                listed(primitive_takes, FeatureField::Sides, key!("cmd-sides"), sides),
                listed(primitive_takes, FeatureField::Height, key!("f-height"), height),
            ],
        }
    }

    /// A tube not under its ring makes the torus pass through itself.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        match self.shape {
            PrimitiveShape::Torus { .. } => {
                let ring = read.get(FeatureField::Radius)?;
                let tube = read.get(FeatureField::SecondRadius)?;
                (tube >= ring)
                    .then(|| read.refuse_at(FeatureField::SecondRadius, Phrase::new(key!("torus-tube-not-under-ring"))))
            }
            PrimitiveShape::Box { .. }
            | PrimitiveShape::Cylinder { .. }
            | PrimitiveShape::Sphere { .. }
            | PrimitiveShape::Cone { .. }
            | PrimitiveShape::Prism { .. } => None,
        }
    }

    fn combine(&self) -> Option<Combine> {
        Some(self.combine)
    }

    fn intent(&self) -> Option<Intent> {
        Some(combine_intent(self.combine))
    }
}

/// A profile takes one region at least; faces of bodies alone are a profile of their own. Regions of several sketches
/// are taken when they lie in one plane, which the rebuild judges on their planes as laid.
fn some_profile(read: &Read<'_>, profiles: &[Id<ContourRec>], faces: &[FaceRef]) -> Option<Refusal> {
    (profiles.is_empty() && faces.is_empty()).then(|| read.refuse(Phrase::new(key!("feature-no-profile"))))
}

/// The profile of a revolve: one region at least ([`some_profile`]), every region of one sketch - the axis it turns
/// about is read in that sketch.
fn one_sketch(read: &Read<'_>, profiles: &[Id<ContourRec>], faces: &[FaceRef]) -> Option<Refusal> {
    if let Some(refusal) = some_profile(read, profiles, faces) {
        return Some(refusal);
    }
    of_many_sketches(read.view, profiles).then(|| read.refuse(Phrase::new(key!("fill-many-sketches"))))
}

/// WHETHER `profiles` LIE IN MORE THAN ONE SKETCH: what a revolve refuses, its axis read in its one sketch. A contour
/// gone counts for no sketch.
pub(crate) fn of_many_sketches(view: DocView<'_>, profiles: &[Id<ContourRec>]) -> bool {
    let sketches: BTreeSet<Id<SketchRec>> =
        profiles.iter().filter_map(|c| view.sketch_of(AnyId::Contour(*c))).collect();
    sketches.len() > 1
}

/// How the axis of a revolve stands to the plane of its sketch, as far as the document says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AxisAgainstPlane {
    /// Square to the plane: the profile turns in its own plane and makes nothing.
    Square,
    /// Not square: an axis of the sketch or a line of it lies in the plane, and a datum axis given by hand that is not
    /// along the normal.
    Across,
    /// The geometry's to say: an axis from an edge, a face or two points, a direction held by a formula, a sketch on a
    /// face or on a plane the document does not place outright.
    Unjudged,
}

/// How the axis of `revolve` stands to its sketch plane. Judged where the document holds both directions: a sketch on
/// a base plane or on a datum plane given outright or offset from a base plane untilted, and a datum axis given by
/// hand. Reported behaviour: an axis picked normal to the sketch plane was taken, and Enter laid a red empty body.
fn axis_against_plane(read: &Read<'_>, revolve: &RevolveFeature) -> AxisAgainstPlane {
    let axis = match &revolve.axis {
        RevolveAxis::Datum(axis) => *axis,
        RevolveAxis::Body(_) => return AxisAgainstPlane::Unjudged,
        RevolveAxis::Sketch(_) | RevolveAxis::Line(_) => return AxisAgainstPlane::Across,
    };
    judged_axis(read, revolve, axis).unwrap_or(AxisAgainstPlane::Unjudged)
}

/// The verdict on a datum axis, `None` where the document does not hold the directions.
fn judged_axis(read: &Read<'_>, revolve: &RevolveFeature, axis: Id<AxisRec>) -> Option<AxisAgainstPlane> {
    let sketch = revolve.profiles.first().and_then(|c| read.view.sketch_of(AnyId::Contour(*c)))?;
    let normal = plane_normal(read, &read.view.sketch(sketch)?.plane)?;
    let direction = match &read.view.axis(axis)?.def {
        AxisDef::Manual { direction, .. } => literal_xyz(direction)?,
        AxisDef::TwoPoints { .. } | AxisDef::FromEdge { .. } | AxisDef::FromFace { .. } | AxisDef::GoneBody { .. } => {
            return None;
        }
    };
    let unit = direction.unit()?;
    Some(if unit.get().cross(normal.get()).length() <= tol::PARALLEL.sin() {
        AxisAgainstPlane::Square
    } else {
        AxisAgainstPlane::Across
    })
}

/// The normal of a sketch plane, where the document holds it; read only up to its sign (square or not to an axis).
fn plane_normal(read: &Read<'_>, plane: &SketchPlane) -> Option<Unit3> {
    match plane {
        SketchPlane::World(base) => Some(base.frame().normal()),
        SketchPlane::Datum(id) => match &read.view.plane(*id)?.def {
            PlaneDef::Manual { normal, .. } => Some(*normal),
            PlaneDef::Offset(offset) => match offset.from {
                OffsetBase::World(base) if untilted(&offset.tilt.about_x) && untilted(&offset.tilt.about_y) => {
                    Some(base.frame().normal())
                }
                OffsetBase::World(_) | OffsetBase::Face(_) | OffsetBase::Plane(_) | OffsetBase::GoneBody(_) => None,
            },
        },
        SketchPlane::Face { .. } => None,
    }
}

/// Whether a tilt is a plain zero.
fn untilted(value: &Value) -> bool {
    literal(value).is_some_and(|n| n.abs() <= tol::VALUE)
}

/// The number a value holds when it is a plain number.
fn literal(value: &Value) -> Option<f64> {
    value.input().plain_number()
}

/// Three values that are all plain numbers, as a vector.
fn literal_xyz(values: &XyzValues) -> Option<Vec3> {
    Some(Vec3 { x: literal(&values.x)?, y: literal(&values.y)?, z: literal(&values.z)? })
}
