//! WHAT THE PROPERTIES OF A PICKED DATUM SAY, read from a revision of the document and its derived data: the facts the
//! released cards of a work plane, a datum point and a datum axis showed, as data - the name, the nodes that read it,
//! how it is placed with its numbers, and where it stands.
//!
//! The released cards listed under "Depends on it" the operations that take the datum (a split, a mirror, a circular
//! pattern about an axis) and not the sketches lying on a plane: a sketch took no input from its plane there. The same
//! nodes are listed here. Nothing is listed under "Built on": the released datum took no input either.

use qymcad_doc::{
    AnyId, Axis3, AxisDef, AxisRec, BasePlane, DatumNumber, DatumRec, FeatureKind, Id, Node, OffsetBase, PlaneDef,
    PlaneRec, PointDef, PointRec,
};
use qymcad_math::{Point3, Vec3};
use qymcad_phrase::{Arg, DisplayName, Phrase, key};
use qymcad_rebuild::{DatumPlace, Derived};

use crate::datum_change::PointChoice;
use crate::look::record_words;
use crate::node_card::{CardNumber, card_number, dependents};
use crate::rows::TreeInput;

/// How a work plane is placed, as the released card offered it.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaneFrom {
    /// Given outright: a point on it, its normal and the turn about the normal.
    Manual {
        /// A point on the plane.
        origin: Point3,
        /// Its normal.
        normal: Vec3,
        /// The turn of its X axis about the normal, degrees.
        turn: CardNumber,
    },
    /// Offset from a base plane of the world.
    Base {
        /// The base plane.
        base: BasePlane,
        /// The offset, mm.
        offset: CardNumber,
    },
    /// Offset from a face of a body, or from another work plane.
    Face {
        /// The name of the body that holds the face, or of the plane it is offset from (a body that is gone by the
        /// number its file kept); `None` when the plane it is offset from is gone.
        of: Option<DisplayName>,
        /// The offset, mm.
        offset: CardNumber,
    },
}

/// THE CARD OF A WORK PLANE.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaneCard {
    /// The plane.
    pub plane: Id<PlaneRec>,
    /// Its name, as its row says it.
    pub name: DisplayName,
    /// The operations that take it.
    pub dependents: Vec<DisplayName>,
    /// How it is placed.
    pub from: PlaneFrom,
    /// Where it stands, in the frame of its part: its origin and normal; `None` before it is placed.
    pub at: Option<DatumAt>,
}

/// Where a plane or an axis stands: a point of it and its normal or direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatumAt {
    /// A point of it.
    pub origin: Point3,
    /// The normal of a plane, the direction of an axis.
    pub direction: Vec3,
}

/// How a datum axis is placed, as the released card offered it.
#[derive(Clone, Debug, PartialEq)]
pub enum AxisFrom {
    /// Given by hand: its origin and its direction as numbers, X, Y, Z each.
    Manual {
        /// The coordinates of its origin.
        origin: Vec<CardNumber>,
        /// The numbers of its direction, of any length.
        direction: Vec<CardNumber>,
    },
    /// Through two datum points.
    TwoPoints {
        /// The point it starts at.
        from: PointChoice,
        /// The point it runs towards.
        to: PointChoice,
    },
    /// Along an edge or the axis of a face of a body.
    OnBody,
}

/// THE CARD OF A DATUM AXIS.
#[derive(Clone, Debug, PartialEq)]
pub struct AxisCard {
    /// The axis.
    pub axis: Id<AxisRec>,
    /// Its name, as its row says it.
    pub name: DisplayName,
    /// The operations that take it.
    pub dependents: Vec<DisplayName>,
    /// How it is placed.
    pub from: AxisFrom,
    /// Where it stands: a point of it and its direction; `None` before it is placed.
    pub at: Option<DatumAt>,
    /// The datum points it may run through ([`crate::axis_points`]).
    pub points: Vec<PointChoice>,
}

/// THE CARD OF A DATUM POINT.
#[derive(Clone, Debug, PartialEq)]
pub struct PointCard {
    /// Its name, as its row says it.
    pub name: DisplayName,
    /// The operations that take it.
    pub dependents: Vec<DisplayName>,
    /// Its coordinates as numbers, X, Y, Z; empty for a point at a vertex.
    pub coordinates: Vec<CardNumber>,
    /// Where it stands; `None` before it is placed.
    pub at: Option<Point3>,
}

/// The operations that take the datum of `node`: the nodes reading it, sketches left out as the released card left
/// them.
fn operations_reading(input: &TreeInput<'_>, derived: &Derived, node: &Node) -> Vec<DisplayName> {
    let doc = input.doc;
    let sketches: Vec<DisplayName> = doc
        .timeline()
        .in_order()
        .filter(|n| matches!(n.kind, FeatureKind::Sketch(_)))
        .map(|n| crate::node_card::node_words(doc, n))
        .collect();
    dependents(doc, derived, node).into_iter().filter(|name| !sketches.contains(name)).collect()
}

/// The number `field` of `datum`, under the key the released card wrote it under.
fn datum_number(input: &TreeInput<'_>, datum: DatumRec, field: DatumNumber, label: &'static str) -> CardNumber {
    card_number(input, label, Some(&datum.key(field)))
}

/// The card of the work plane `plane`; `None` when the document holds no such plane or no node of it.
#[must_use]
pub fn plane_card(input: &TreeInput<'_>, derived: &Derived, plane: Id<PlaneRec>) -> Option<PlaneCard> {
    let doc = input.doc;
    let record = doc.plane(plane)?;
    let node = qymcad_doc::node_holding(doc, AnyId::Plane(plane))?;
    let number = |field| datum_number(input, DatumRec::Plane(plane), field, "dist");
    let from = match &record.def {
        PlaneDef::Manual { origin, normal, carried: _ } => PlaneFrom::Manual {
            origin: *origin,
            normal: normal.get(),
            turn: datum_number(input, DatumRec::Plane(plane), DatumNumber::Turn, "turn"),
        },
        PlaneDef::Offset(offset) => match &offset.from {
            OffsetBase::World(base) => PlaneFrom::Base { base: *base, offset: number(DatumNumber::Offset) },
            OffsetBase::Face(_) => {
                let mut refs = qymcad_doc::RefSet::new();
                qymcad_doc::Record::refs(record, &mut refs);
                let of = refs.bodies().first().map(|body| crate::bodies::body_words(input, *body));
                PlaneFrom::Face { of, offset: number(DatumNumber::Offset) }
            }
            OffsetBase::Plane(other) => {
                let of = qymcad_doc::node_holding(doc, AnyId::Plane(*other)).map(|n| record_words(doc, n));
                PlaneFrom::Face { of, offset: number(DatumNumber::Offset) }
            }
            // the released card named a body that is gone by its number, the one its file kept
            OffsetBase::GoneBody(body) => {
                let gone = Phrase::new(key!("pp-body-n")).with("b", Arg::Text(body.node.raw().to_string()));
                PlaneFrom::Face { of: Some(DisplayName::Made(gone)), offset: number(DatumNumber::Offset) }
            }
        },
    };
    let at = match derived.datums().get(&AnyId::Plane(plane)) {
        Some(DatumPlace::Plane(placed)) => {
            Some(DatumAt { origin: placed.frame.origin, direction: placed.frame.normal().get() })
        }
        Some(DatumPlace::Axis(_) | DatumPlace::Point(_)) | None => None,
    };
    Some(PlaneCard {
        plane,
        name: record_words(doc, node),
        dependents: operations_reading(input, derived, node),
        from,
        at,
    })
}

/// The card of the datum axis `axis`; `None` when the document holds no such axis or no node of it.
#[must_use]
pub fn axis_card(input: &TreeInput<'_>, derived: &Derived, axis: Id<AxisRec>) -> Option<AxisCard> {
    let doc = input.doc;
    let record = doc.axis(axis)?;
    let node = qymcad_doc::node_holding(doc, AnyId::Axis(axis))?;
    let point_of = |point: Id<PointRec>| PointChoice {
        point,
        name: qymcad_doc::node_holding(doc, AnyId::Point(point))
            .map_or_else(|| qymcad_doc::display_name(&doc, AnyId::Point(point)), |n| record_words(doc, n)),
    };
    let from = match &record.def {
        AxisDef::Manual { .. } => {
            let number = |field, label| datum_number(input, DatumRec::Axis(axis), field, label);
            AxisFrom::Manual {
                origin: COORDINATES.iter().map(|at| number(DatumNumber::At(at.axis), at.label)).collect(),
                direction: COORDINATES.iter().map(|at| number(DatumNumber::Direction(at.axis), at.along)).collect(),
            }
        }
        AxisDef::TwoPoints { from, to } => AxisFrom::TwoPoints { from: point_of(*from), to: point_of(*to) },
        AxisDef::FromEdge { .. } | AxisDef::FromFace { .. } | AxisDef::GoneBody { .. } => AxisFrom::OnBody,
    };
    let at = match derived.datums().get(&AnyId::Axis(axis)) {
        Some(DatumPlace::Axis(line)) => Some(DatumAt { origin: line.origin, direction: line.direction.get() }),
        Some(DatumPlace::Plane(_) | DatumPlace::Point(_)) | None => None,
    };
    Some(AxisCard {
        axis,
        name: record_words(doc, node),
        dependents: operations_reading(input, derived, node),
        from,
        at,
        points: crate::axis_points(doc, axis),
    })
}

/// A world axis of the numbers of a datum given by hand and the keys the released cards wrote them under: a
/// coordinate, a number of a direction.
struct Coordinate {
    axis: Axis3,
    label: &'static str,
    along: &'static str,
}

/// The numbers of a datum given by hand, X, Y, Z.
const COORDINATES: [Coordinate; 3] = [
    Coordinate { axis: Axis3::X, label: "x", along: "dx" },
    Coordinate { axis: Axis3::Y, label: "y", along: "dy" },
    Coordinate { axis: Axis3::Z, label: "z", along: "dz" },
];

/// The card of the datum point `point`; `None` when the document holds no such point or no node of it.
#[must_use]
pub fn point_card(input: &TreeInput<'_>, derived: &Derived, point: Id<PointRec>) -> Option<PointCard> {
    let doc = input.doc;
    let record = doc.point(point)?;
    let node = qymcad_doc::node_holding(doc, AnyId::Point(point))?;
    let coordinates = match record.def {
        PointDef::Manual { .. } => COORDINATES
            .iter()
            .map(|at| {
                let field = DatumNumber::At(at.axis);
                datum_number(input, DatumRec::Point(point), field, at.label)
            })
            .collect(),
        PointDef::AtVertex { .. } => Vec::new(),
    };
    let at = match derived.datums().get(&AnyId::Point(point)) {
        Some(DatumPlace::Point(at)) => Some(*at),
        Some(DatumPlace::Plane(_) | DatumPlace::Axis(_)) | None => None,
    };
    Some(PointCard {
        name: record_words(doc, node),
        dependents: operations_reading(input, derived, node),
        coordinates,
        at,
    })
}
