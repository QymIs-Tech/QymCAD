//! The sizes of corner requests judged and changed, and the dimension each size of a sketch request is kept as.
//!
//! A size a tool types for a sketch request ([`crate::SketchSize`]) is judged by its own spec
//! ([`crate::sketch_size_spec`]) at the input it was typed at. Where the request keeps the size, it keeps it as a
//! dimension of what it made: the width and the height of a rectangle between its corners, the length of a slot between
//! the centres of its ends and its width between the ends of its first arc, the radius of a polygon's circle, the
//! radius, the chord or the arc length of a rounding, the legs or the leg and the angle of a bevel, the distance of an
//! offset, the radius of a touching circle. [`size_key`] finds that dimension on the record, so a name typed with the
//! size and a tool reopened on the record reach the same value. A size set again is laid by [`lay_sizes`] and its value
//! written by [`write_values`], for a figure resized and a corner resized alike, the dimension that holds it found by
//! the one comparison of what two dimensions measure ([`same_measure`]).
//!
//! A rounding or a bevel resized ([`resize`]) changes the dimension it keeps its size by, or the measure of it: a
//! rounding given by its chord after its radius keeps its chord from then on, as a bevel given by its angle after two
//! legs keeps its angle in place of the second leg.

mod room;

pub(super) use room::{Turned, leg_past_its_side, past_a_side};
use room::{far_end, sizes_cut};

use qymcad_curve2::{ArmPair, Curve, End, MeetReach, Segment2, rounding_within};
use qymcad_doc::{
    AnyId, ArcPoints, ConstraintKind, ConstraintRec, DimMode, Dimension, DimensionValue, DistanceAxis, DocView, Edit,
    EntityKind, EntityRec, Evaluation, FigureRec, FigureShape, Id, LinePoints, Refusal, RoundSize, SketchPointRec,
    SketchRec, StoreEdit, ValueInput, ValueKey, set_value,
};
use qymcad_math::{Angle, Length, Point2};

use super::check::judged;
use super::corner::{
    BevelBy, BevelLine, KeptBy, RoundBy, Size, Touches, arc_between, bevel_angle, kept_round, leg_to, line_points,
    radius_on, round_measure,
};
use super::draw::default_label;
use super::geometry::whole_line;
use super::work::Work;
use crate::{
    Applied, CornerSize, CornerTool, FIRST_LEG_CODE, PointPlace, SECOND_LEG_CODE, SketchSize, Specs, sketch_size_spec,
};

/// The distance of an offset judged by its spec at its input, and the offset as it is laid by it
/// ([`super::offset::laying`]): one door for the check and the write.
pub(super) fn offset_laying(
    values: &dyn qymcad_value::Scope,
    offset: &crate::OffsetItems,
) -> Result<super::offset::Laying, Refusal> {
    let distance = judged(values, &offset.distance, sketch_size_spec(SketchSize::OffsetDistance), "distance")?;
    Ok(super::offset::laying(offset, distance))
}

/// The sizes of a corner tool, each judged by its spec at the input it was typed at.
pub(super) fn corner_size(values: &dyn qymcad_value::Scope, tool: &CornerTool) -> Result<Size, Refusal> {
    let spec = sketch_size_spec;
    match tool {
        CornerTool::Fillet { radius } => {
            judged(values, radius, spec(SketchSize::FilletRadius), "radius").map(|r| Size::Round(RoundBy::Radius(r)))
        }
        CornerTool::FilletChord { chord } => {
            judged(values, chord, spec(SketchSize::FilletChord), "chord").map(|c| Size::Round(RoundBy::Chord(c)))
        }
        CornerTool::FilletArc { length } => {
            judged(values, length, spec(SketchSize::FilletArc), "length").map(|l| Size::Round(RoundBy::Arc(l)))
        }
        CornerTool::ChamferEqual { cut } => {
            judged(values, cut, spec(SketchSize::ChamferCut), "cut").map(|cut| Size::Bevel(BevelBy::Equal { cut }))
        }
        // the touch points of a rounding of two distances stand where the legs of a bevel of them would end
        CornerTool::Chamfer { first, second } | CornerTool::FilletTwo { first, second } => {
            Ok(Size::Bevel(BevelBy::Legs {
                first: judged(values, first, spec(SketchSize::ChamferLeg), FIRST_LEG_CODE)?,
                second: judged(values, second, spec(SketchSize::ChamferSecondLeg), SECOND_LEG_CODE)?,
            }))
        }
        CornerTool::ChamferAngle { leg, angle } => Ok(Size::Bevel(BevelBy::Angled {
            leg: judged(values, leg, spec(SketchSize::ChamferLeg), "leg")?,
            angle: Angle::degrees(judged(values, angle, spec(SketchSize::ChamferAngle), "angle")?),
        })),
    }
}

/// A dimension held and one asked, compared.
#[derive(Clone, Copy)]
pub(super) struct Measures<'k> {
    /// The one the sketch holds.
    pub(super) held: &'k ConstraintKind,
    /// The one asked for.
    pub(super) asked: &'k ConstraintKind,
}

/// Whether two constraints measure the same: a distance between the same two points (either way round) along the same
/// axis, the size of the same circle, or the length of the same arc. THE comparison by which a size finds the
/// dimension that keeps it.
pub(super) fn same_measure(pair: Measures<'_>) -> bool {
    match (pair.held, pair.asked) {
        (
            ConstraintKind::Distance { first, second, axis },
            ConstraintKind::Distance { first: other_first, second: other_second, axis: other_axis },
        ) => {
            axis == other_axis
                && ((first == other_first && second == other_second)
                    || (first == other_second && second == other_first))
        }
        (ConstraintKind::Diameter { centre, .. }, ConstraintKind::Diameter { centre: other, .. }) => centre == other,
        (ConstraintKind::ArcLength { arc }, ConstraintKind::ArcLength { arc: other }) => arc == other,
        (_, _) => false,
    }
}

/// The first dimension of the sketch whose kind passes `test`.
fn dimension_where(sketch: &SketchRec, test: impl Fn(&ConstraintKind) -> bool) -> Option<Id<ConstraintRec>> {
    sketch.constraints.iter().find(|c| c.dimension.is_some() && test(&c.kind)).map(|c| c.id)
}

/// The dimension of the sketch that measures what `asked` measures ([`same_measure`]).
pub(super) fn held_dimension(sketch: &SketchRec, asked: &ConstraintKind) -> Option<Id<ConstraintRec>> {
    dimension_where(sketch, |held| same_measure(Measures { held, asked }))
}

/// Every way a rounding keeps its size.
const ROUND_WAYS: [KeptBy; 3] = [KeptBy::Radius, KeptBy::Chord, KeptBy::Arc];

/// The centres of the two end arcs of a slot.
struct SlotCentres {
    /// The centre of the first end.
    first: Id<SketchPointRec>,
    /// The centre of the second end.
    second: Id<SketchPointRec>,
}

/// The centres of the end arcs of the slot `figure`; `None` unless it has exactly two.
fn slot_centres(sketch: &SketchRec, figure: &FigureRec) -> Option<SlotCentres> {
    let centres: Vec<Id<SketchPointRec>> =
        figure.curves.iter().filter_map(|c| arc_of(sketch, *c)).map(|arc| arc.centre).collect();
    let [first, second] = centres[..] else { return None };
    Some(SlotCentres { first, second })
}

/// The dimension a size of a figure is kept as: the width of a rectangle along its first side and its height along
/// its second, the length of a slot between the centres of its ends and its width between the two ends of its first arc,
/// the radius of the circle a polygon stands on, the side of a polygon as the distance between its first two corners.
/// `None` for a size the figure does not have.
pub(super) fn figure_measure(sketch: &SketchRec, figure: &FigureRec, size: SketchSize) -> Option<ConstraintKind> {
    let along = |first, second| ConstraintKind::Distance { first, second, axis: DistanceAxis::Aligned };
    match (&figure.shape, size) {
        (FigureShape::Rectangle(frame), SketchSize::RectWidth) => {
            Some(along(frame.corners.first, frame.corners.second))
        }
        (FigureShape::Rectangle(frame), SketchSize::RectHeight) => {
            Some(along(frame.corners.second, frame.corners.third))
        }
        (FigureShape::Slot, SketchSize::SlotLength) => {
            slot_centres(sketch, figure).map(|ends| along(ends.first, ends.second))
        }
        (FigureShape::Slot, SketchSize::SlotWidth) => {
            let end = figure.curves.iter().find_map(|c| arc_of(sketch, *c))?;
            Some(along(end.start, end.end))
        }
        (FigureShape::Polygon(frame), SketchSize::PolygonRadius) => {
            let EntityKind::Circle { centre, .. } = sketch.entities.get(frame.circle)?.kind else { return None };
            Some(ConstraintKind::Diameter { centre, size: RoundSize::Radius })
        }
        (FigureShape::Polygon(_), SketchSize::PolygonSide) => {
            first_side(sketch, figure).map(|side| along(side.start, side.end))
        }
        _ => None,
    }
}

/// The first side of a polygon figure: the line between its first two corners, the one its side is measured on.
fn first_side(sketch: &SketchRec, figure: &FigureRec) -> Option<LinePoints> {
    figure.curves.iter().find_map(|curve| line_points(sketch, *curve))
}

/// A size to keep as a dimension: the dimension that holds it now, if one does, what that measures from now on, and
/// the value.
pub(super) struct SizeKept {
    /// The dimension held, when there is one.
    pub(super) held: Option<Id<ConstraintRec>>,
    /// What it measures from now on.
    pub(super) kind: ConstraintKind,
    /// Its value now.
    pub(super) value: ValueInput,
    /// Whether it drives the sketch or stands as a reference showing what it measures; `None` keeps the mode of the
    /// one held, and a new one drives.
    pub(super) mode: Option<DimMode>,
}

/// A dimension held already whose value is written once the sketch is put back.
pub(super) struct Written {
    /// The dimension.
    constraint: Id<ConstraintRec>,
    /// Its value now.
    value: ValueInput,
}

/// Lays sizes in the working copy: a dimension held that measured the size another way measures it as asked from
/// then on, a size no dimension holds gets a new one at its value. Answers the dimensions held, whose values
/// [`write_values`] writes once the sketch is put back, through the one value door that judges them.
///
/// # Errors
///
/// The refusal of a store of the sketch.
pub(super) fn lay_sizes(work: &mut Work<'_, '_>, sizes: Vec<SizeKept>) -> Result<Vec<Written>, Refusal> {
    let mut written = Vec::new();
    for size in sizes {
        if let Some(held) = size.held {
            if let Some(c) = StoreEdit::over(&mut work.sketch.constraints).get_mut(held) {
                if !same_measure(Measures { held: &c.kind, asked: &size.kind }) {
                    c.kind = size.kind;
                }
                if let (Some(dimension), Some(mode)) = (c.dimension.as_mut(), size.mode) {
                    dimension.mode = mode;
                }
            }
            // a reference shows what it measures: no value is written into it
            if size.mode != Some(DimMode::Driven) {
                written.push(Written { constraint: held, value: size.value });
            }
        } else {
            let mode = size.mode.unwrap_or(DimMode::Driving);
            let dimension = Dimension {
                value: qymcad_doc::Value::typed(size.value.clone()),
                mode,
                label: default_label(),
                kept: None,
            };
            work.constraint_with(size.kind, Some(dimension))?;
        }
    }
    Ok(written)
}

/// Writes the values of the dimensions [`lay_sizes`] found held, in the sketch `sketch` put back.
///
/// # Errors
///
/// The refusal of a value.
pub(super) fn write_values(edit: &mut Edit<'_>, sketch: Id<SketchRec>, written: Vec<Written>) -> Result<(), Refusal> {
    for Written { constraint, value } in written {
        let key = ValueKey::Dimension(DimensionValue { sketch, constraint });
        set_value(edit, key, &value, &Specs)?;
    }
    Ok(())
}

/// The dimension of a bevel `line` besides its first leg: the leg to its second end, or the angle at its first end.
fn bevel_second(sketch: &SketchRec, line: LinePoints) -> Option<Id<ConstraintRec>> {
    leg_to(sketch, line.end).or_else(|| bevel_angle_of(sketch, line))
}

/// The angle dimension of a bevel `line`: between a line to its first end and the bevel line.
fn bevel_angle_of(sketch: &SketchRec, line: LinePoints) -> Option<Id<ConstraintRec>> {
    dimension_where(
        sketch,
        |k| matches!(k, ConstraintKind::AngleLines { first, second } if first.end == line.start && *second == line),
    )
}

/// Where the way of the first side of the bevel `corner` to its sharp is measured from: the far end of a line of the
/// sketch ending at the bevel's first end (the side cut back), or the sharp itself where the side is another curve.
fn side_way(sketch: &SketchRec, corner: Id<EntityRec>, sharp: Id<SketchPointRec>) -> Id<SketchPointRec> {
    let first = cut_ends(sketch, corner).map(|ends| ends.start);
    first.and_then(|end| far_end(sketch, corner, end)).unwrap_or(sharp)
}

/// The sharp of a bevel: where its first leg is measured from.
fn sharp_of(sketch: &SketchRec, first_leg: Id<ConstraintRec>) -> Option<Id<SketchPointRec>> {
    match sketch.constraints.get(first_leg).map(|c| &c.kind) {
        Some(ConstraintKind::Distance { first, .. }) => Some(*first),
        Some(_) | None => None,
    }
}

/// The arc of a rounding.
fn arc_of(sketch: &SketchRec, corner: Id<EntityRec>) -> Option<ArcPoints> {
    match sketch.entities.get(corner).map(|e| &e.kind) {
        Some(EntityKind::Arc(arc)) => Some(*arc),
        Some(
            EntityKind::Line(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. },
        )
        | None => None,
    }
}

/// Whether the corner `op` names takes the size it asks: a rounding is an arc; a bevel is a line with a leg to its
/// first end and a leg to its second end or an angle at its first.
pub(super) fn resize_fits(sketch: &SketchRec, op: &CornerSize) -> bool {
    match (kept_round(&op.tool), &op.tool) {
        (Some(_), _) => arc_of(sketch, op.corner).is_some(),
        (None, CornerTool::ChamferEqual { .. }) => {
            line_points(sketch, op.corner).is_some_and(|line| cut_dimension(sketch, line).is_some())
        }
        (None, _) => cut_ends(sketch, op.corner)
            .is_some_and(|line| leg_to(sketch, line.start).is_some() && bevel_second(sketch, line).is_some()),
    }
}

/// The ends of the cut of a corner held by legs: the line of a bevel, or the arc of the ellipse of a rounding of two
/// distances from its start to its end.
fn cut_ends(sketch: &SketchRec, corner: Id<EntityRec>) -> Option<LinePoints> {
    match &sketch.entities.get(corner)?.kind {
        EntityKind::Line(line) => Some(*line),
        EntityKind::Ellipse { span: Some(span), .. } => Some(LinePoints { start: span.from, end: span.to }),
        EntityKind::Ellipse { span: None, .. }
        | EntityKind::Arc(_)
        | EntityKind::Circle { .. }
        | EntityKind::Spline { .. } => None,
    }
}

/// THE POINTS A DIMENSION MOVES when its value changes: those of the cut it sizes where it sizes a cut corner - the
/// ends and the centre of a rounding by its chord, the ends of a bevel or of a rounding of two distances and the
/// points of its ellipse, never the sharp nor the far end of a side - else every point it names. A chord names the
/// ends of its arc alone: the centre held, no other chord was reached, and the solve moved the neighbours 0.8 mm.
pub(super) fn points_sized(sketch: &SketchRec, sized: &ConstraintRec) -> Vec<Id<SketchPointRec>> {
    let mut named = Vec::new();
    sized.kind.each_point(&mut |point| named.push(point));
    let cut = sketch.entities.iter().find_map(|curve| cut_sized(sketch, curve, &Sized { by: sized, named: &named }));
    cut.unwrap_or(named)
}

/// A dimension and the points it names.
struct Sized<'k> {
    by: &'k ConstraintRec,
    named: &'k [Id<SketchPointRec>],
}

/// The points of `curve` where it is the cut of a corner `sized` is a size of.
fn cut_sized(sketch: &SketchRec, curve: &EntityRec, sized: &Sized<'_>) -> Option<Vec<Id<SketchPointRec>>> {
    if let EntityKind::Arc(arc) = &curve.kind {
        let chord = round_measure(KeptBy::Chord, *arc);
        return same_measure(Measures { held: &sized.by.kind, asked: &chord }).then(|| curve.kind.points());
    }
    let ends = cut_ends(sketch, curve.id)
        .filter(|ends| sized.named.contains(&ends.start) || sized.named.contains(&ends.end))?;
    sizes_cut(sketch, curve, sized.by).then(|| curve.kind.points().into_iter().chain([ends.start, ends.end]).collect())
}

/// What holds the cut of a corner: its sharp, the dimension of its first leg and that of its second leg or its angle.
struct CutHeld {
    sharp: Id<SketchPointRec>,
    first: Id<ConstraintRec>,
    second: Id<ConstraintRec>,
}

/// What holds the cut of the ends `ends`; `None` for a curve that is no cut. The sharp of a cut is the end of no curve:
/// a line dimensioned from a corner of the drawing is no bevel. Nor is a side cut back, whose one end a leg is
/// measured to, nor a line both ends of which are dimensioned from the frame or from points apart.
fn cut_held(sketch: &SketchRec, ends: LinePoints) -> Option<CutHeld> {
    let first = leg_to(sketch, ends.start)?;
    let sharp = sharp_of(sketch, first)?;
    let drawn = sketch.frame.holds(sharp) || sketch.entities.iter().any(|e| e.kind.stands_on(|on| on == sharp));
    let second = match leg_to(sketch, ends.end) {
        Some(leg) => Some(leg).filter(|leg| sharp_of(sketch, *leg) == Some(sharp)),
        None => bevel_angle_of(sketch, ends),
    }?;
    (!drawn).then_some(CutHeld { sharp, first, second })
}

/// THE ROUNDINGS OF TWO DISTANCES THE DIMENSIONS `moved` SIZE, SEATED FOR THEIR NEW NUMBERS before the solve: the touch
/// points put at their distances from the sharp, the ellipse where the rounding of them stands. From where it stood
/// the solve did not reach one that passes through a circle, whose axes have no direction (4.5 and 2 made 2.1 and 2),
/// and the neighbours gave way by 1.2 mm.
pub(super) fn seat_two_distances(sketch: &mut SketchRec, moved: &[Id<ConstraintRec>], now: &Evaluation) {
    if moved.is_empty() {
        return;
    }
    let ovals = sketch.entities.iter().filter(|e| matches!(e.kind, EntityKind::Ellipse { span: Some(_), .. }));
    let seats: Vec<PointPlace> = ovals.filter_map(|oval| oval_seat(sketch, oval, moved, now)).flatten().collect();
    let mut points = StoreEdit::over(&mut sketch.points);
    for seat in seats {
        if let Some(point) = points.get_mut(seat.point) {
            point.at = seat.to;
        }
    }
}

/// Where the points of the rounding of two distances `oval` stand at the numbers `now`; `None` where none of `moved`
/// sizes it.
fn oval_seat(
    sketch: &SketchRec,
    oval: &EntityRec,
    moved: &[Id<ConstraintRec>],
    now: &Evaluation,
) -> Option<Vec<PointPlace>> {
    let EntityKind::Ellipse { frame, .. } = &oval.kind else { return None };
    let ends = cut_ends(sketch, oval.id)?;
    let held = cut_held(sketch, ends)?;
    if !(moved.contains(&held.first) || moved.contains(&held.second)) {
        return None;
    }
    let sharp = sketch.point_at(held.sharp)?;
    let touch = |end, leg| {
        let way = (sketch.point_at(end)? - sharp).unit()?;
        let key = ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: leg });
        Some(sharp + way.get() * now.number(&key).ok()?)
    };
    let touches = Touches { sharp, first: touch(ends.start, held.first)?, second: touch(ends.end, held.second)? };
    let arc = arc_between(&touches)?;
    Some(vec![
        PointPlace { point: ends.start, to: touches.first },
        PointPlace { point: ends.end, to: touches.second },
        PointPlace { point: frame.centre, to: arc.centre },
        PointPlace { point: frame.major, to: arc.centre + arc.major },
        PointPlace { point: frame.minor, to: arc.centre + arc.minor },
    ])
}

/// The dimension of the cut of a bevel of equal legs: the length of its line.
fn cut_dimension(sketch: &SketchRec, line: LinePoints) -> Option<Id<ConstraintRec>> {
    held_dimension(
        sketch,
        &ConstraintKind::Distance { first: line.start, second: line.end, axis: DistanceAxis::Aligned },
    )
}

/// The sizes a corner resized keeps: the dimension of a rounding by its radius, chord or arc length, whichever way
/// it measured the rounding before; the first leg of a bevel and its second leg or its angle.
fn resized(sketch: &SketchRec, op: &CornerSize) -> Result<Vec<SizeKept>, Refusal> {
    if let Some(kept) = kept_round(&op.tool) {
        let arc = arc_of(sketch, op.corner).ok_or_else(super::refusals::not_a_corner)?;
        let held = dimension_where(sketch, |held| {
            ROUND_WAYS.iter().any(|by| same_measure(Measures { held, asked: &round_measure(*by, arc) }))
        });
        return Ok(vec![SizeKept { held, kind: round_measure(kept.by, arc), value: kept.value.clone(), mode: None }]);
    }
    let line = cut_ends(sketch, op.corner).ok_or_else(super::refusals::not_a_corner)?;
    if let CornerTool::ChamferEqual { cut } = &op.tool {
        let held = cut_dimension(sketch, line).ok_or_else(super::refusals::not_a_corner)?;
        let kind = ConstraintKind::Distance { first: line.start, second: line.end, axis: DistanceAxis::Aligned };
        return Ok(vec![SizeKept { held: Some(held), kind, value: cut.clone(), mode: None }]);
    }
    let first = leg_to(sketch, line.start).ok_or_else(super::refusals::not_a_corner)?;
    let second = bevel_second(sketch, line).ok_or_else(super::refusals::not_a_corner)?;
    let sharp = sharp_of(sketch, first).ok_or_else(super::refusals::not_a_corner)?;
    let leg = |to| ConstraintKind::Distance { first: sharp, second: to, axis: DistanceAxis::Aligned };
    let first_leg =
        |value: &ValueInput| SizeKept { held: Some(first), kind: leg(line.start), value: value.clone(), mode: None };
    match &op.tool {
        CornerTool::Chamfer { first: one, second: two } | CornerTool::FilletTwo { first: one, second: two } => {
            Ok(vec![
                first_leg(one),
                SizeKept { held: Some(second), kind: leg(line.end), value: two.clone(), mode: None },
            ])
        }
        CornerTool::ChamferAngle { leg: one, angle } => Ok(vec![
            first_leg(one),
            SizeKept {
                held: Some(second),
                kind: bevel_angle(BevelLine { start: line.start, end: line.end }, side_way(sketch, op.corner, sharp)),
                value: angle.clone(),
                mode: None,
            },
        ]),
        CornerTool::ChamferEqual { .. }
        | CornerTool::Fillet { .. }
        | CornerTool::FilletChord { .. }
        | CornerTool::FilletArc { .. } => Err(super::refusals::not_a_corner()),
    }
}

/// Changes the size of a corner: the dimension a rounding keeps its radius, chord or arc length by, or the legs or the
/// leg and the angle of a bevel; a dimension that measured the size another way measures it the way asked from then
/// on, and a rounding that kept none gets one.
pub(super) fn resize(edit: &mut Edit<'_>, op: &CornerSize) -> Result<Applied, Refusal> {
    let size = corner_size(super::work::numbers(edit).as_ref(), &op.tool)?;
    let mut work = Work::open(edit, op.sketch)?;
    let sizes = resized(&work.sketch, op)?;
    if let Size::Round(by) = size {
        seat_rounding(&mut work, op.corner, by);
    }
    let written = lay_sizes(&mut work, sizes)?;
    let applied = work.close()?;
    write_values(edit, op.sketch, written)?;
    Ok(applied)
}

/// THE ROUNDING `corner` OF TWO LINES SEATED FOR ITS NEW SIZE before the solve: the points where it touches the lines
/// and its centre put where the rounding of that size stands on the sharp corner the lines make.
/// Solved from where the arc stood, the
/// solve spread the change over the free points: a square's corner rounded 8 and given 10 brought its bottom side
/// 0.8 mm down. An arc that does not join two lines is left to the solve.
fn seat_rounding(work: &mut Work<'_, '_>, corner: Id<EntityRec>, by: RoundBy) {
    let Some(arc) = arc_of(&work.sketch, corner) else { return };
    let far = |end| far_end(&work.sketch, corner, end);
    let (Some(first_far), Some(second_far)) = (far(arc.start), far(arc.end)) else { return };
    let (Some(o1), Some(t1), Some(o2), Some(t2)) =
        (work.at(first_far), work.at(arc.start), work.at(second_far), work.at(arc.end))
    else {
        return;
    };
    let Some(seat) = rounding_seat(RoundingLines { o1, t1, o2, t2 }, by) else { return };
    work.move_point(arc.start, seat.first);
    work.move_point(arc.end, seat.second);
    work.move_point(arc.centre, seat.centre);
}

/// The two lines of a rounding: each from its far end to the end the rounding touches.
#[derive(Clone, Copy)]
struct RoundingLines {
    o1: Point2,
    t1: Point2,
    o2: Point2,
    t2: Point2,
}

/// Where a rounding of the size `by` stands on the sharp corner of two lines.
struct Seat {
    first: Point2,
    second: Point2,
    centre: Point2,
}

/// The share of each line a re-seated rounding touches within, as released: a size too large for the lines is held
/// to the largest that touches within 98 % of the shorter one.
const SEAT_SHARE: f64 = 0.98;

/// The least opening and the least turn of a corner a rounding is re-seated on, radians: a corner nearly straight or
/// nearly folded back onto itself is left to the solve, as released.
const SEAT_LEAST_ANGLE: f64 = 1e-3;

/// The two straight sides of a corner, each from its far end.
struct Sides {
    first: Segment2,
    second: Segment2,
}

/// The sharp of a corner: where its two sides, run on, meet; `None` where they are parallel or of no length.
fn sharp_between(sides: &Sides) -> Option<Point2> {
    Some(whole_line(sides.first)?.meet(&whole_line(sides.second)?, MeetReach::Stitch).first()?.at)
}

/// The seat of a rounding of the size `by` on the lines `lines`: the corner of the two lines run on to where they
/// cross, rounded by [`rounding_within`] the share of each line [`SEAT_SHARE`]. `None` where the lines are parallel,
/// the corner nearly straight or folded back, or the size makes no rounding.
fn rounding_seat(lines: RoundingLines, by: RoundBy) -> Option<Seat> {
    let RoundingLines { o1, t1, o2, t2 } = lines;
    let sharp = sharp_between(&Sides { first: Segment2 { from: o1, to: t1 }, second: Segment2 { from: o2, to: t2 } })?;
    let first = Curve::Line(Segment2 { from: sharp, to: o1 });
    let second = Curve::Line(Segment2 { from: sharp, to: o2 });
    let pair = ArmPair { first: &first, first_end: End::Start, second: &second, second_end: End::Start };
    let turn = pair.turn()?.to_radians();
    if turn < SEAT_LEAST_ANGLE || core::f64::consts::PI - turn < SEAT_LEAST_ANGLE {
        return None;
    }
    let found = rounding_within(pair, Length::mm(radius_on(pair, by)?), SEAT_SHARE)?;
    Some(Seat { first: found.first.point, second: found.second.point, centre: found.centre })
}

/// The dimension a rounding `entity` keeps its size by in the way `by`.
fn round_key(sketch: &SketchRec, entity: Id<EntityRec>, by: KeptBy) -> Option<Id<ConstraintRec>> {
    held_dimension(sketch, &round_measure(by, arc_of(sketch, entity)?))
}

/// Every dimension a size of a sketch request laid on `record`, the record the request made: the one
/// [`size_key`] finds, or both legs of a bevel for a size of equal legs ([`SketchSize::ChamferEqualLegs`]).
pub(crate) fn size_keys(size: SketchSize, record: AnyId, view: DocView<'_>) -> Vec<ValueKey> {
    match size {
        SketchSize::ChamferEqualLegs => [SketchSize::ChamferLeg, SketchSize::ChamferSecondLeg]
            .into_iter()
            .filter_map(|leg| size_key(leg, record, view))
            .collect(),
        SketchSize::RectWidth
        | SketchSize::RectHeight
        | SketchSize::SlotLength
        | SketchSize::SlotWidth
        | SketchSize::PolygonRadius
        | SketchSize::PolygonSide
        | SketchSize::FilletRadius
        | SketchSize::FilletChord
        | SketchSize::FilletArc
        | SketchSize::ChamferLeg
        | SketchSize::ChamferSecondLeg
        | SketchSize::ChamferCut
        | SketchSize::ChamferAngle
        | SketchSize::OffsetDistance
        | SketchSize::TouchingRadius
        | SketchSize::RotateTurn
        | SketchSize::ScaleFactor => size_key(size, record, view).into_iter().collect(),
        // the place of an arc is laid as no dimension
        SketchSize::ArcCentre | SketchSize::ArcEndAngle => Vec::new(),
    }
}

/// The dimension a size of a sketch request is kept as on `record`, the record the request made or the one a tool
/// edits; `None` where the record keeps no such size (a polygon sized by its circle asked for its side, a rotation, a
/// scale).
pub(crate) fn size_key(size: SketchSize, record: AnyId, view: DocView<'_>) -> Option<ValueKey> {
    let id = view.sketch_of(record)?;
    let sketch = view.sketch(id)?;
    let constraint = match (size, record) {
        (
            SketchSize::RectWidth
            | SketchSize::RectHeight
            | SketchSize::SlotLength
            | SketchSize::SlotWidth
            | SketchSize::PolygonRadius
            | SketchSize::PolygonSide,
            AnyId::Figure(figure),
        ) => held_dimension(sketch, &figure_measure(sketch, sketch.figures.get(figure)?, size)?),
        // a size of a figure laid as a dimension of its own in the same step (a box typed and named before Enter): the
        // name goes to that dimension. Reported behaviour: a driver given in the box of a new shape laid no dimension
        // and the name was lost.
        (
            SketchSize::RectWidth
            | SketchSize::RectHeight
            | SketchSize::SlotLength
            | SketchSize::SlotWidth
            | SketchSize::PolygonRadius
            | SketchSize::PolygonSide,
            AnyId::Constraint(constraint),
        ) => {
            // the name goes to the dimension made only where it measures this size of a figure of the sketch
            let held = sketch.constraints.get(constraint).filter(|c| c.dimension.is_some())?;
            let measures = sketch.figures.iter().any(|figure| {
                figure_measure(sketch, figure, size)
                    .is_some_and(|asked| same_measure(Measures { held: &held.kind, asked: &asked }))
            });
            measures.then_some(constraint)
        }
        (SketchSize::FilletRadius, AnyId::Entity(entity)) => round_key(sketch, entity, KeptBy::Radius),
        (SketchSize::FilletChord, AnyId::Entity(entity)) => round_key(sketch, entity, KeptBy::Chord),
        (SketchSize::FilletArc, AnyId::Entity(entity)) => round_key(sketch, entity, KeptBy::Arc),
        // the legs of a bevel and of a rounding of two distances alike, from the ends of the cut ([`cut_ends`])
        (SketchSize::ChamferLeg | SketchSize::ChamferEqualLegs, AnyId::Entity(entity)) => {
            leg_to(sketch, cut_ends(sketch, entity)?.start)
        }
        (SketchSize::ChamferSecondLeg, AnyId::Entity(entity)) => leg_to(sketch, cut_ends(sketch, entity)?.end),
        (SketchSize::ChamferAngle, AnyId::Entity(entity)) => bevel_angle_of(sketch, line_points(sketch, entity)?),
        (SketchSize::ChamferCut, AnyId::Entity(entity)) => cut_dimension(sketch, line_points(sketch, entity)?),
        (SketchSize::OffsetDistance, AnyId::Offset(offset)) => sketch.offsets.get(offset)?.dimension,
        // the distance an offset of lines and of round curves laid on each copy and at its joints: a dimension of its
        // own (to a point of a line, between edges, aligned between the ends at a joint), held by no offset record,
        // which keeps the distance of a copy of an ellipse or a spline only; an offset lays no dimension but its
        // distance
        (SketchSize::OffsetDistance, AnyId::Constraint(constraint)) => {
            sketch.constraints.get(constraint)?.dimension.as_ref().map(|_| constraint)
        }
        (SketchSize::TouchingRadius, AnyId::Entity(entity)) => {
            let EntityKind::Circle { centre, .. } = sketch.entities.get(entity)?.kind else { return None };
            dimension_where(
                sketch,
                |k| matches!(k, ConstraintKind::Diameter { centre: at, size: RoundSize::Radius } if *at == centre),
            )
        }
        _ => None,
    }?;
    Some(ValueKey::Dimension(DimensionValue { sketch: id, constraint }))
}
