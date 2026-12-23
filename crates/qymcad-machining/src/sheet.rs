//! THE SHEET A SKETCH CUTS, as the CAD gives it now: a plate by the closed contours of a sketch of a part, for a part
//! worked with no body built of it. The one job owned here: what such a sheet is - its print, where it lies and how far
//! it reaches - read off the sketch with no kernel. The plate itself is built by the program as its copy is taken
//! ([`qymcad_ops::ShapeOf::Plate`]).

use qymcad_cam::{CurveRun, OwnOutlines, SheetSource};
use qymcad_curve2::Map2;
use qymcad_doc::{AnyId, ComponentRec, Id, Refusal, SketchRec};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Angle, Bits128, Box2, Frame3, Length, Placement, Point2, Point3, Span3, Unit3, Vec2, tol};
use qymcad_ops::{RegionRuns, RunsAsk, SketchRead, plate_contours};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::DrawnLine;

use crate::section::told;
use crate::taken::{InPart, run_in_part};

#[cfg(test)]
mod tests;

/// A sheet as the sketch gives it now.
#[derive(Clone, Debug)]
pub(crate) struct SheetSeen {
    /// The component the sketch is drawn in.
    pub(crate) component: Id<ComponentRec>,
    /// Its print ([`SheetSource::print`]).
    pub(crate) print: Bits128,
    /// Where its component stands in the world.
    pub(crate) placed: Placement,
    /// The box of it there.
    pub(crate) extent: Span3,
    /// The box of it in the plane of the sketch, its depth under zero.
    pub(crate) laid: Span3,
    /// Its convex outline in the world, seen from above.
    pub(crate) outline: Vec<Point2>,
}

/// Why a sketch cuts no sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SheetSaid {
    /// No contour of it closes.
    NoOutline,
    /// The sketch is gone, or stands in no part.
    Gone,
}

impl Said for SheetSaid {
    fn phrase(&self) -> Phrase {
        match self {
            SheetSaid::NoOutline => Phrase::new(key!("cam-sheet-no-outline")),
            SheetSaid::Gone => Phrase::new(key!("cam-sheet-gone")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SheetSaid::NoOutline | SheetSaid::Gone => Tone::Refusal,
        }
    }
}

/// WHETHER `sketch` CUTS A SHEET: a contour of it closes.
pub(crate) fn cuts_sheet(sketch: &SketchRec) -> bool {
    !plate_contours(sketch).outlines.is_empty()
}

/// The runs of the contours of `sheet` in the frame of its component, as its sketch gives them now.
///
/// # Errors
///
/// The sketch is gone or closes no contour; the refusal of its reading - not placed yet by the rebuild.
fn runs_of(read: SketchRead<'_>, sheet: SheetSource) -> Result<InPart, Refusal> {
    let sketch = read.doc.sketch(sheet.sketch()).ok_or_else(|| told(&SheetSaid::Gone))?;
    let picks: Vec<AnyId> = plate_contours(sketch).all().map(AnyId::Contour).collect();
    if picks.is_empty() {
        return Err(told(&SheetSaid::NoOutline));
    }
    run_in_part(read, RunsAsk { picks: &picks, region: RegionRuns::Outline })
}

/// THE PRINT OF `sheet` AS ITS SKETCH GIVES IT NOW ([`SheetSource::print`]) alone: what tells after every rebuild
/// whether a part brought in changed, with none of its box and its outline measured ([`seen`]).
///
/// # Errors
///
/// Those of [`seen`].
pub(crate) fn print_now(read: SketchRead<'_>, sheet: SheetSource) -> Result<Bits128, Refusal> {
    let run = runs_of(read, sheet)?;
    Ok(sheet.print(run.plane, &run.runs))
}

/// THE SHEET `sheet` AS ITS SKETCH GIVES IT NOW: the runs of its contours ([`plate_contours`]) in the frame of its
/// component for the print, as the curves of an operation are; its box in the world by how far those curves reach.
///
/// # Errors
///
/// The sketch is gone or closes no contour; the refusal of its reading - not placed yet by the rebuild.
pub(crate) fn seen(read: SketchRead<'_>, sheet: SheetSource) -> Result<SheetSeen, Refusal> {
    let run = runs_of(read, sheet)?;
    did(WorkKind::SheetMeasured, 1);
    let reach = |frame: Frame3, axis: Unit3| {
        Reached { frame, runs: &run.runs, thickness: sheet.thickness() }
            .along(axis)
            .ok_or_else(|| told(&SheetSaid::NoOutline))
    };
    Ok(SheetSeen {
        component: run.drawn.component,
        print: sheet.print(run.plane, &run.runs),
        placed: run.placed,
        extent: boxed(|axis| reach(run.world, axis))?,
        laid: boxed(|axis| reach(Frame3::WORLD, axis))?,
        outline: plate_of(&run, sheet).seen_on(Frame3::WORLD),
    })
}

/// THE CONVEX OUTLINES OF `sheet` ALONG THE AXES OF ITS COMPONENT, as its sketch gives it now: what is kept with its
/// copy as it is brought in.
///
/// # Errors
///
/// Those of [`seen`].
pub(crate) fn sides(read: SketchRead<'_>, sheet: SheetSource) -> Result<OwnOutlines, Refusal> {
    let run = runs_of(read, sheet)?;
    let plate = plate_of(&run, sheet);
    Ok(OwnOutlines::of(|plane| plate.seen_on(plane.moved(run.placed))))
}

/// THE OUTLINES OF `sheet` AS A DRAWING in the plane of its sketch: a line to a contour, its curves laid as points,
/// first and last at its ends.
///
/// # Errors
///
/// Those of [`seen`].
pub(crate) fn outlines(read: SketchRead<'_>, sheet: SheetSource) -> Result<Vec<DrawnLine>, Refusal> {
    let run = runs_of(read, sheet)?;
    let laid = |run: &CurveRun| run.curves.iter().flat_map(|curve| curve.polyline(tol::SAG_MAX)).collect();
    Ok(run.runs.iter().map(|run| DrawnLine { points: laid(run) }).collect())
}

/// The plate `sheet` cuts where its component stands in the world, by the runs of its sketch.
fn plate_of(run: &InPart, sheet: SheetSource) -> Reached<'_> {
    Reached { frame: run.world, runs: &run.runs, thickness: sheet.thickness() }
}

/// The box that reaches along each axis as far as `reach` says.
fn boxed(reach: impl Fn(Unit3) -> Result<Reach, Refusal>) -> Result<Span3, Refusal> {
    let along = Along { x: reach(Unit3::X)?, y: reach(Unit3::Y)?, z: reach(Unit3::Z)? };
    let Along { x, y, z } = along;
    Ok(Span3 { min: Point3 { x: x.low, y: y.low, z: z.low }, max: Point3 { x: x.high, y: y.high, z: z.high } })
}

/// How far something reaches along the three axes.
struct Along {
    x: Reach,
    y: Reach,
    z: Reach,
}

/// How far something reaches along an axis.
#[derive(Clone, Copy)]
struct Reach {
    low: f64,
    high: f64,
}

/// A plate on a plane: its curves there and how thick it is against the normal.
struct Reached<'a> {
    frame: Frame3,
    runs: &'a [CurveRun],
    thickness: Length,
}

impl Reached<'_> {
    /// Its convex outline seen along the normal of `plane`, in that frame: that of its curves, laid as points, on its
    /// face and on the far side.
    fn seen_on(&self, plane: Frame3) -> Vec<Point2> {
        let Reached { frame, runs, thickness } = self;
        let down = frame.normal().get() * -thickness.mm;
        let points = runs.iter().flat_map(|run| &run.curves).flat_map(|curve| curve.polyline(tol::SAG_MAX));
        qymcad_math::hull(points.flat_map(|at| {
            let face = frame.lift(at);
            [plane.project(face), plane.project(face + down)]
        }))
    }

    /// HOW FAR THE PLATE REACHES ALONG `axis`, exact for a plane turned any way: the axis seen in the plane is one
    /// direction there, along which the curves reach as far as the box of them turned to it; the far side is the same
    /// curves carried against the normal. The box of the plane's own box carried is 41 % wider for a disc on a part
    /// turned by 45 deg. `None` for no curve.
    fn along(&self, axis: Unit3) -> Option<Reach> {
        let Reached { frame, runs, thickness } = self;
        let seen = Vec2 { x: frame.x.get().dot(axis.get()), y: frame.y.get().dot(axis.get()) };
        let turned = Map2::turn(Point2::ORIGIN, Angle::radians(-seen.heading().to_radians()));
        let boxes = runs.iter().flat_map(|run| &run.curves).filter_map(|curve| match curve.mapped(turned).bounds() {
            Box2::Spanned(span) => Some([span.min, span.max]),
            Box2::Empty => None,
        });
        let Box2::Spanned(flat) = Box2::of_points(boxes.flatten()) else { return None };
        let base = frame.origin.to_vec().dot(axis.get());
        let far = -thickness.mm * frame.normal().get().dot(axis.get());
        let low = flat.min.x * seen.length() + far.min(0.0);
        let high = flat.max.x * seen.length() + far.max(0.0);
        Some(Reach { low: base + low, high: base + high })
    }
}
