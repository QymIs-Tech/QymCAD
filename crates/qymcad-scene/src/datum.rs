//! The planes and axes of the view as they are drawn: the datums of the document and the three base planes of the
//! component worked in, each with the shape it is drawn as. The one job owned here is "the size a plane or an axis is
//! drawn at": the pick takes a plane where its square is drawn and an axis along the piece drawn, and the drawing lays
//! the same square and the same piece, so neither keeps a size of its own.
//!
//! Reported behaviour: the square of a plane was sized by one rule where it was drawn and by another where it was
//! picked, and a datum axis was taken off the line the person saw. The sizes live here alone.

use qymcad_doc::{BasePlane, ComponentRec, Id};
use qymcad_math::{AxisLine, Frame3, Length, Point2, Point3, Span3, tol};
use qymcad_rebuild::DatumPlace;

use crate::Look;

/// The half side of the square a plane is drawn as, as a share of the diagonal of the bodies shown: a plane as large
/// as a third of the model reads as a plane of it and leaves the model in sight.
const PLANE_SHARE: f64 = 0.3;

/// The least half side of a plane's square: the square of an empty scene, and of a small part, stays large enough to
/// be seen and clicked.
const PLANE_LEAST: Length = Length::mm(60.0);

/// The largest half side of a plane's square, so the square of a large assembly stays within it.
const PLANE_MOST: Length = Length::mm(500.0);

/// The half side of the square a datum plane is drawn and picked as, whatever the model: 50 mm across, as the
/// released view drew a work plane. The base planes keep their share of the model.
pub(crate) const DATUM_PLANE_HALF: Length = Length::mm(25.0);

/// How far a datum axis is drawn either way from its origin: the line a person sees and clicks, and the piece the
/// preview of an axis in hand is drawn as.
pub const AXIS_HALF: Length = Length::mm(45.0);

/// The square a plane is drawn as: about the origin of its frame, along the frame's axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnSquare {
    /// The plane, in the world.
    pub frame: Frame3,
    /// Half of its side.
    pub half: Length,
}

/// Where a line meets a drawn plane: the square of a plane, or the plane of a sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneMet {
    /// How far along the line, from its origin.
    pub t: f64,
    /// The point met, in the world.
    pub at: Point3,
}

impl DrawnSquare {
    /// Its corners in the world, in order round it, counter-clockwise seen from the side its normal points to.
    #[must_use]
    pub fn corners(&self) -> [Point3; 4] {
        let h = self.half.mm;
        [Point2 { x: -h, y: -h }, Point2 { x: h, y: -h }, Point2 { x: h, y: h }, Point2 { x: -h, y: h }]
            .map(|p| self.frame.lift(p))
    }

    /// Where `line` meets the square; `None` when it runs along the plane or passes beside the square. The depth of a
    /// plane is read where the line meets it, not at the middle of its square: a slanted plane is nearer at one side.
    #[must_use]
    pub fn meet(&self, line: AxisLine) -> Option<PlaneMet> {
        let met = plane_met(self.frame, line)?;
        let local = self.frame.project(met.at);
        (local.x.abs() <= self.half.mm && local.y.abs() <= self.half.mm).then_some(met)
    }
}

/// A straight piece the scene draws in the world, from one end to the other: the piece a datum axis is drawn as, and
/// the piece of an edge or of a line the pick measures and the picture clips at the near plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnPiece {
    /// One end.
    pub from: Point3,
    /// The other end.
    pub to: Point3,
}

/// What a datum is drawn as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DatumShape {
    /// A plane: a square about its origin.
    Square(DrawnSquare),
    /// An axis: a piece either way from its origin.
    Piece(DrawnPiece),
    /// A point: a dot.
    Dot(Point3),
}

/// One base plane of the component worked in, shown in the view: what a sketch, a mirror or a section takes as a plane
/// where no body and no datum is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneBasePlane {
    /// Which plane.
    pub plane: BasePlane,
    /// The component whose plane it is: the one worked in.
    pub owner: Id<ComponentRec>,
    /// The square it is drawn as, in the world.
    pub square: DrawnSquare,
    /// How it looks.
    pub look: Look,
}

/// Where `line` meets the plane of `frame`; `None` when it runs along it, its direction within [`tol::DIRECTION`] of
/// the plane.
#[must_use]
pub fn plane_met(frame: Frame3, line: AxisLine) -> Option<PlaneMet> {
    let normal = frame.normal().get();
    let d = line.direction.get();
    let across = d.dot(normal);
    if across.abs() <= tol::DIRECTION {
        return None;
    }
    let t = (frame.origin - line.origin).dot(normal) / across;
    Some(PlaneMet { t, at: line.origin + d * t })
}

/// The half side of every plane's square in a scene whose bodies span `bodies`: the share of their diagonal, within
/// the least and the largest half side.
pub(crate) fn plane_half(bodies: Option<Span3>) -> Length {
    match bodies {
        Some(Span3 { min, max }) => Length::mm((min.distance(max) * PLANE_SHARE).clamp(PLANE_LEAST.mm, PLANE_MOST.mm)),
        None => PLANE_LEAST,
    }
}

/// The shape a datum standing at `place` in the world is drawn as, its plane's square of half side `half`.
pub(crate) fn shape_of(place: DatumPlace, half: Length) -> DatumShape {
    match place {
        DatumPlace::Plane(stands) => DatumShape::Square(DrawnSquare { frame: stands.frame, half }),
        DatumPlace::Axis(axis) => {
            let way = axis.direction.get() * AXIS_HALF.mm;
            DatumShape::Piece(DrawnPiece { from: axis.origin - way, to: axis.origin + way })
        }
        DatumPlace::Point(point) => DatumShape::Dot(point),
    }
}
