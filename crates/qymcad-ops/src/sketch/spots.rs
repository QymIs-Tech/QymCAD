//! THE PLACES OF A SKETCH A HOLE IS CUT AT, as the CAD reads them now: a lone point picked, the centre and the
//! diameter of a circle picked, every lone point and every circle drawn of a sketch picked whole; a point that stands
//! at a circle taken once, with the circle's diameter; in the plane of the sketch, with where that plane stands in the
//! world. The one job owned here: picks of a sketch read as places of holes, for a reader that keeps them away from the
//! sketch.

use qymcad_curve2::{Curve, Sweep};
use qymcad_doc::{AnyId, EntityKind, EntityRec, Id, LaidCurves, SketchPointRec, SketchRec};
use qymcad_math::{Frame3, Length, Point2, tol};

use super::runs::{RunsRefused, SketchRead, one_sketch};

/// The places of holes picks of one sketch make.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchSpots {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// Its plane in the world.
    pub plane: Frame3,
    /// The places, in the order picked, each once.
    pub spots: Vec<SketchSpot>,
}

/// One place of a hole in the plane of a sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SketchSpot {
    /// The point or the circle of the sketch it is of; the circle where a point stands at one.
    pub of: AnyId,
    /// Where it stands.
    pub at: Point2,
    /// The diameter of the circle it is the centre of; `None` for a lone point, which takes the cutter's.
    pub across: Option<Length>,
}

/// THE PLACES OF HOLES THE PICKS OF ONE SKETCH MAKE: a point its place, a whole circle drawn its centre and diameter,
/// the sketch itself every lone point and every circle drawn of it; each place once - a point at a circle stands for
/// the circle - in the order picked; every circle as laid.
///
/// # Errors
///
/// [`RunsRefused::NothingOfSketch`], [`RunsRefused::TwoSketches`], [`RunsRefused::Unseated`];
/// [`RunsRefused::Construction`] for a circle that is a construction aid; [`RunsRefused::NotASpot`] for a curve that is
/// no whole circle, a pick of a text or a contour, or a sketch with no lone point and no circle.
pub fn sketch_spots(read: SketchRead<'_>, picks: &[AnyId]) -> Result<SketchSpots, RunsRefused> {
    let sketch_id = one_sketch(read.doc, picks)?;
    let sketch = read.doc.sketch(sketch_id).ok_or(RunsRefused::NothingOfSketch)?;
    let plane = read.facts.sketch_plane(sketch_id).ok_or(RunsRefused::Unseated)?;
    let relaid = super::relaid::relaid(sketch, read.facts);
    let on = SpotRead { sketch, laid: LaidCurves::Over(&relaid) };
    let mut spots: Vec<SketchSpot> = Vec::new();
    for pick in picks {
        for spot in on.spots_of(*pick)? {
            put_once(&mut spots, spot);
        }
    }
    if spots.is_empty() {
        return Err(RunsRefused::NotASpot);
    }
    Ok(SketchSpots { sketch: sketch_id, plane, spots })
}

/// `spot` put in `spots`, once: a place met again keeps the diameter of a circle either of the two had.
fn put_once(spots: &mut Vec<SketchSpot>, spot: SketchSpot) {
    match spots.iter_mut().find(|held| held.at.distance(spot.at) <= tol::SAME_POINT.mm) {
        Some(held) if held.across.is_none() && spot.across.is_some() => *held = SketchSpot { at: held.at, ..spot },
        Some(_) => {}
        None => spots.push(spot),
    }
}

/// A sketch with its curves as laid.
#[derive(Clone, Copy)]
struct SpotRead<'a> {
    sketch: &'a SketchRec,
    laid: LaidCurves<'a>,
}

impl SpotRead<'_> {
    /// The places one pick makes.
    fn spots_of(self, pick: AnyId) -> Result<Vec<SketchSpot>, RunsRefused> {
        match pick {
            AnyId::SketchPoint(point) => Ok(vec![self.point(point)?]),
            AnyId::Entity(curve) => {
                let entity = self.sketch.entities.get(curve).ok_or(RunsRefused::NothingOfSketch)?;
                if !self.sketch.draws(curve) {
                    return Err(RunsRefused::Construction);
                }
                self.circle(entity).map(|spot| vec![spot]).ok_or(RunsRefused::NotASpot)
            }
            AnyId::Sketch(_) => {
                let points = self.sketch.lone_points().map(|point| SketchSpot {
                    of: AnyId::SketchPoint(point.id),
                    at: point.at,
                    across: None,
                });
                let drawn = self.sketch.entities.iter().filter(|entity| self.sketch.draws(entity.id));
                let circles = drawn.filter(|entity| matches!(entity.kind, EntityKind::Circle { .. }));
                Ok(points.chain(circles.filter_map(|entity| self.circle(entity))).collect())
            }
            AnyId::Text(_) | AnyId::Contour(_) => Err(RunsRefused::NotASpot),
            AnyId::Param(_)
            | AnyId::Constraint(_)
            | AnyId::Figure(_)
            | AnyId::Pattern(_)
            | AnyId::Note(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Node(_)
            | AnyId::Plane(_)
            | AnyId::Point(_)
            | AnyId::Axis(_)
            | AnyId::Component(_)
            | AnyId::Connector(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::CompPattern(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_)
            | AnyId::FreeContour(_) => Err(RunsRefused::NothingOfSketch),
        }
    }

    /// The place of the point `point`.
    fn point(self, point: Id<SketchPointRec>) -> Result<SketchSpot, RunsRefused> {
        let record = self.sketch.points.get(point).ok_or(RunsRefused::NothingOfSketch)?;
        Ok(SketchSpot { of: AnyId::SketchPoint(point), at: record.at, across: None })
    }

    /// The centre and the diameter of `entity` laid as a whole circle; `None` for any other curve.
    fn circle(self, entity: &EntityRec) -> Option<SketchSpot> {
        match self.sketch.curve_as_laid(entity, self.laid)? {
            Curve::Round(round) if round.sweep == Sweep::Whole => {
                let across = Some(Length::mm(2.0 * round.radius));
                Some(SketchSpot { of: AnyId::Entity(entity.id), at: round.centre, across })
            }
            Curve::Round(_) | Curve::Line(_) | Curve::Spline(_) | Curve::Oval(_) => None,
        }
    }
}
