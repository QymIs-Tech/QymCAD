//! What the counts of a sketch lay: the sides of a regular polygon and the copies of a pattern, laid again from their
//! evaluated counts inside the run that changed a count, the ids of the corners, sides and copies that stay kept (a
//! constraint or a dimension on them stays with them). Drawing a polygon and making a pattern go through the same
//! laying, so a polygon drawn with six sides and one changed to six are the same records.

use qymcad_curve2::Map2;
use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, Edit, EntityKind, EntityRec, Evaluation, FigureRec, FigureShape, Id,
    LinePoints, OnCircle, PatternRec, PointImage, Refusal, SketchItem, SketchItemValue, SketchPointRec, SketchRec,
    StoreEdit, ValueKey,
};
use qymcad_value::{CountRange, Limits, count_of};

use super::copy::{Carry, Copying, copy_through};
use super::follow::instance_maps;
use super::shapes::{CornerAt, PolygonRing};
use super::work::Work;
use crate::remove::{deletion, remove_all};
use crate::{Applied, Cascade, DeleteItems, PatternAt, SketchItems};

/// The fewest and most sides of a regular polygon, as its spec declares them.
const SIDES: CountRange = CountRange { min: 3, max: 64 };

/// Lays the sides of every polygon and the copies of every pattern whose evaluated count differs from what is laid.
pub(crate) fn materialise_counts(edit: &mut Edit<'_>, evaluation: &Evaluation) -> Result<(), Refusal> {
    let sketches: Vec<Id<SketchRec>> = edit.view().sketches().ids().collect();
    for id in sketches {
        let Some(sketch) = edit.view().sketch(id).cloned() else {
            continue;
        };
        for figure in sketch.figures.iter() {
            let FigureShape::Polygon(_) = figure.shape else {
                continue;
            };
            let key = ValueKey::SketchItem(SketchItemValue { sketch: id, item: SketchItem::PolygonSides(figure.id) });
            let Some(sides) = evaluation.number(&key).ok().and_then(|n| count_of(n, SIDES)) else {
                continue;
            };
            let sides = usize::try_from(sides).unwrap_or(usize::MAX);
            if sides_of(&sketch, figure).len() != sides {
                let mut work = Work::open(edit, id)?;
                let gone = lay_polygon(&mut work, figure.id, PolygonSides { count: sides, first: None })?;
                work.close()?;
                drop_records(edit, &gone)?;
            }
        }
        let base = edit.base().clone();
        let before = base.view().sketch(id).cloned();
        for pattern in sketch.patterns.iter() {
            let Some(maps) = instance_maps(&sketch, pattern, evaluation) else {
                continue;
            };
            let total = maps.len();
            let limit = usize::try_from(Limits::MAX_PATTERN_INSTANCES).unwrap_or(usize::MAX);
            if total > limit {
                return Err(super::refusals::pattern_too_large(Some(pattern.id), total));
            }
            // THE COPIES ARE LAID AGAIN WHEN THE PATTERN CHANGES - its record, the numbers of its layout, or the shape
            // of a curve of its source beyond its points (the tangents of a spline) - and only then: between changes
            // the solve holds them as the images of their source
            let changed = before
                .as_ref()
                .and_then(|s| {
                    let p = s.patterns.get(pattern.id)?;
                    let reshaped = p
                        .source
                        .iter()
                        .any(|e| s.entities.get(*e).map(|o| &o.kind) != sketch.entities.get(*e).map(|n| &n.kind));
                    let moved = instance_maps(s, p, &base.evaluation)
                        .is_none_or(|was| !same_maps(Layings { was: &was, now: &maps }));
                    Some(p != pattern || reshaped || moved)
                })
                .unwrap_or(true);
            if changed {
                relay_pattern(edit, PatternAt { sketch: id, pattern: pattern.id }, &maps)?;
            }
        }
    }
    Ok(())
}

/// Whether two sets of the maps of a pattern take every instance to the same place ([`Map2::same_as`]): the maps of a
/// pattern along a path or a row on a line are read from the solved curves, and the noise of a solve lays no copy
/// again.
fn same_maps(layings: Layings<'_>) -> bool {
    let Layings { was, now } = layings;
    was.len() == now.len() && was.iter().zip(now).all(|(a, b)| a.same_as(*b))
}

/// The maps of a pattern before a run and after it.
#[derive(Clone, Copy)]
struct Layings<'a> {
    was: &'a [Map2],
    now: &'a [Map2],
}

/// Removes records a laying let go of, by the one delete policy.
pub(super) fn drop_records(edit: &mut Edit<'_>, gone: &[AnyId]) -> Result<(), Refusal> {
    if gone.is_empty() {
        return Ok(());
    }
    let doomed = deletion(edit.view().as_view(), gone, Cascade::Alone);
    remove_all(edit, &doomed)
}

/// THE CORNERS OF A POLYGON FIGURE IN ORDER ROUND IT: the start of each of its sides ([`sides_of`]).
pub(super) fn corners_of(sketch: &SketchRec, figure: &FigureRec) -> Vec<Id<SketchPointRec>> {
    sides_of(sketch, figure)
        .iter()
        .filter_map(|side| match sketch.entities.get(*side).map(|e| &e.kind) {
            Some(EntityKind::Line(line)) => Some(line.start),
            Some(
                EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. },
            )
            | None => None,
        })
        .collect()
}

/// The sides of a polygon figure, in order round it.
pub(super) fn sides_of(sketch: &SketchRec, figure: &FigureRec) -> Vec<Id<EntityRec>> {
    figure
        .curves
        .iter()
        .filter(|c| sketch.entities.get(**c).is_some_and(|e| matches!(e.kind, EntityKind::Line(_))))
        .copied()
        .collect()
}

/// How a polygon's sides are laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PolygonSides {
    /// How many.
    pub(super) count: usize,
    /// The angle of the first corner from the centre, in radians; `None` keeps the angle of the first corner laid.
    pub(super) first: Option<f64>,
}

/// Lays the sides of the polygon `figure` as equal sides with their corners on its circle, or touching it (a
/// polygon circumscribed about it, [`OnCircle::Sides`]): the corners and the sides that stay keep their ids, the turn
/// of the first corner is kept, the figure's own constraints are laid again. Answers what was let go of.
///
/// Circumscribed, every side touches the circle, every side but the last is equal to the first, and the first
/// two corners stand as far from the centre: n tangencies and n - 2 equal sides leave the tangent lengths alternating
/// (a rhombus about a circle has equal sides), and the two corners equally far make them one - 2n - 1 equations on
/// 2n + 3 unknowns, the four left the centre, the radius and the turn, none of them repeating another.
pub(super) fn lay_polygon(
    work: &mut Work<'_, '_>,
    figure: Id<FigureRec>,
    lay: PolygonSides,
) -> Result<Vec<AnyId>, Refusal> {
    let sides = lay.count;
    let Some(record) = work.sketch.figures.get(figure).cloned() else {
        return Ok(Vec::new());
    };
    let FigureShape::Polygon(polygon) = &record.shape else {
        return Ok(Vec::new());
    };
    let circle = work.sketch.entities.get(polygon.circle).map(|e| e.kind.clone());
    let Some(EntityKind::Circle { centre, radius }) = circle else {
        return Ok(Vec::new());
    };
    let Some(middle) = work.at(centre) else {
        return Ok(Vec::new());
    };
    let old_sides = sides_of(&work.sketch, &record);
    let old_corners = corners_of(&work.sketch, &record);
    let turn = lay
        .first
        .or_else(|| old_corners.first().and_then(|c| work.at(*c)).map(|p| (p - middle).heading().to_radians()))
        .unwrap_or(0.0);
    let reach = match polygon.on_circle {
        OnCircle::Corners => radius.mm,
        OnCircle::Sides => radius.mm / qymcad_curve2::polygon::RegularRing::apothem_share(sides.max(1)),
    };
    let ring = PolygonRing { middle, radius: reach, first: turn };
    let corners = corners_laid(work, ring, &old_corners, sides)?;
    let lines = sides_laid(work, &corners, &old_sides)?;
    let mut gone: Vec<AnyId> = record.own.iter().map(|c| AnyId::Constraint(*c)).collect();
    gone.extend(old_sides.iter().skip(sides).map(|s| AnyId::Entity(*s)));
    gone.extend(old_corners.iter().skip(sides).map(|p| AnyId::SketchPoint(*p)));
    let own = polygon_held(work, &corners, Circled { centre, radius, on: polygon.on_circle })?;
    let mut curves = vec![polygon.circle];
    curves.extend(lines);
    if let Some(figure) = StoreEdit::over(&mut work.sketch.figures).get_mut(figure) {
        figure.curves = curves;
        figure.own = own;
    }
    Ok(gone)
}

/// The corners of the ring, the corners kept moved onto it and the rest made.
fn corners_laid(
    work: &mut Work<'_, '_>,
    ring: PolygonRing,
    old_corners: &[Id<SketchPointRec>],
    sides: usize,
) -> Result<Vec<Id<SketchPointRec>>, Refusal> {
    let mut corners = Vec::with_capacity(sides);
    for k in 0..sides {
        let at = ring.corner(CornerAt { k, sides });
        match old_corners.get(k) {
            Some(kept) => {
                work.move_point(*kept, at);
                corners.push(*kept);
            }
            None => corners.push(work.point(at)?),
        }
    }
    Ok(corners)
}

/// The sides between the corners, the sides kept reshaped onto them and the rest made.
fn sides_laid(
    work: &mut Work<'_, '_>,
    corners: &[Id<SketchPointRec>],
    old_sides: &[Id<EntityRec>],
) -> Result<Vec<Id<EntityRec>>, Refusal> {
    let sides = corners.len();
    let mut lines = Vec::with_capacity(sides);
    for k in 0..sides {
        let (Some(start), Some(end)) = (corners.get(k), corners.get((k + 1) % sides)) else {
            continue;
        };
        let kind = EntityKind::Line(LinePoints { start: *start, end: *end });
        match old_sides.get(k) {
            Some(kept) => {
                work.reshape(*kept, kind);
                lines.push(*kept);
            }
            None => lines.push(work.entity(kind, qymcad_doc::EntityUse::Geometry)?),
        }
    }
    Ok(lines)
}

/// The circle of a polygon and how the polygon stands on it.
#[derive(Clone, Copy)]
struct Circled {
    centre: Id<SketchPointRec>,
    radius: qymcad_math::Length,
    on: OnCircle,
}

/// The polygon's own constraints: inscribed, its corners on the circle and every side equal to the first;
/// circumscribed, every side touching the circle, the first two corners as far from the centre and every side but
/// the last equal to the first.
fn polygon_held(
    work: &mut Work<'_, '_>,
    corners: &[Id<SketchPointRec>],
    circled: Circled,
) -> Result<Vec<Id<ConstraintRec>>, Refusal> {
    let Circled { centre, radius, on } = circled;
    let sides = corners.len();
    let mut own = Vec::with_capacity(2 * sides);
    let side =
        |k: usize| corners.get(k).zip(corners.get((k + 1) % sides)).map(|(a, b)| LinePoints { start: *a, end: *b });
    let equal_sides = match on {
        OnCircle::Corners => {
            for corner in corners {
                own.push(work.constraint(ConstraintKind::PointOnCircle { point: *corner, centre })?);
            }
            sides
        }
        OnCircle::Sides => {
            for line in (0..sides).filter_map(side) {
                own.push(work.constraint(ConstraintKind::Tangent { line, centre, fallback_radius: radius })?);
            }
            if let (Some(first), Some(second)) = (corners.first(), corners.get(1)) {
                let spoke = |corner: Id<SketchPointRec>| LinePoints { start: centre, end: corner };
                own.push(work.constraint(ConstraintKind::Equal { first: spoke(*first), second: spoke(*second) })?);
            }
            sides.saturating_sub(1)
        }
    };
    if let Some(first) = side(0) {
        for k in 1..equal_sides {
            if let Some(other) = side(k) {
                own.push(work.constraint(ConstraintKind::Equal { first, second: other })?);
            }
        }
    }
    Ok(own)
}

/// LAYS THE COPIES OF A PATTERN AGAIN from its source, through the map of each instance but the first (the source
/// itself): the copies it had go with what stood on them, and each instance is a copy as a mirror makes one - the
/// copies keep the ties and the sizes of the source among themselves ([`super::copy::Carry::Own`]), as references
/// the images hold, every point of a copy stands as the image of its source ([`qymcad_doc::PointImage`]), and each
/// round copy is tied to the radius of its source.
fn relay_pattern(edit: &mut Edit<'_>, at: PatternAt, maps: &[Map2]) -> Result<(), Refusal> {
    let PatternAt { sketch, pattern } = at;
    if drop_laid(edit, at)?.is_none() {
        return Ok(());
    }
    let mut work = Work::open(edit, sketch)?;
    let Some(source) = work.sketch.patterns.get(pattern).map(|p| SketchItems {
        entities: p.source.clone(),
        // the points of the source still in the sketch, each paired with the image laid for it
        points: p.points.iter().copied().filter(|q| work.sketch.points.contains(*q)).collect(),
        ..SketchItems::default()
    }) else {
        return Ok(());
    };
    let mut copies = Vec::new();
    let mut point_copies = Vec::new();
    let mut ties = Vec::new();
    let mut images = Vec::new();
    // the centre of a circle or an arc is what holds its size
    let centres: Vec<Id<SketchPointRec>> = source
        .entities
        .iter()
        .filter_map(|id| work.sketch.entities.get(*id).and_then(|e| e.kind.round_centre()))
        .collect();
    for (instance_at, map) in (1u32..).zip(maps.iter().skip(1)) {
        let instance = copy_through(&mut work, &source.entities, Copying { map: *map, carry: Carry::Own })?;
        // every point the map moves stands as its image, the one tie the copy follows its source by
        images.extend(instance.points.iter().filter(|(from, to)| from != to).map(|(from, to)| PointImage {
            source: *from,
            image: *to,
            instance: instance_at,
        }));
        ties.extend(instance.ties.iter().copied());
        // A COPY OF A ROUND CURVE IS TIED TO THE RADIUS OF ITS SOURCE, which no image holds, so a radius changed on the
        // source is the radius of every round curve of the pattern. Reported behaviour: the copies were curves of
        // their own, and a radius changed on the source changed the source alone.
        for tie in super::copy::radius_ties(&centres, &instance.points) {
            ties.push(work.constraint(tie)?);
        }
        copies.extend(instance.made);
        let alone = super::copy::points::images(&mut work, &source.points, *map)?;
        images.extend(source.points.iter().zip(&alone).map(|(from, to)| PointImage {
            source: *from,
            image: *to,
            instance: instance_at,
        }));
        point_copies.extend(alone);
    }
    if let Some(p) = StoreEdit::over(&mut work.sketch.patterns).get_mut(pattern) {
        p.copies = copies;
        p.point_copies = point_copies;
        p.ties = ties;
        p.images = images;
    }
    work.close()?;
    Ok(())
}

/// THE COPIES A PATTERN LAID TAKEN OFF IT AND DELETED, with what stood on them, its record kept: before it is laid
/// again, deleted, or a mirror laid anew. `None` when the sketch holds no such record; what the delete did otherwise,
/// in place when nothing it laid was left.
pub(super) fn drop_laid(edit: &mut Edit<'_>, at: PatternAt) -> Result<Option<Applied>, Refusal> {
    let mut work = Work::open(edit, at.sketch)?;
    let Some(old) = StoreEdit::over(&mut work.sketch.patterns).get_mut(at.pattern).map(Laid::take) else {
        return Ok(None);
    };
    work.close()?;
    let items = old.still_in(edit.view().sketch(at.sketch));
    if items.entities.is_empty() && items.points.is_empty() && items.constraints.is_empty() {
        return Ok(Some(Applied::in_place()));
    }
    super::items::delete_items(edit, &DeleteItems { sketch: at.sketch, items }).map(Some)
}

/// What a pattern laid, taken off its record before it is laid again or deleted: its copies are parts of the record,
/// and deleted while it still held them they would take the record with them.
pub(super) struct Laid {
    /// The copies of its curves.
    copies: Vec<Id<EntityRec>>,
    /// The free points at the images of its points standing alone.
    point_copies: Vec<Id<SketchPointRec>>,
    /// The ties it laid that name no copy.
    ties: Vec<Id<ConstraintRec>>,
}

impl Laid {
    /// What `pattern` laid, taken off it.
    pub(super) fn take(pattern: &mut PatternRec) -> Laid {
        // the images name the copies: they go with them
        pattern.images.clear();
        Laid {
            copies: core::mem::take(&mut pattern.copies),
            point_copies: core::mem::take(&mut pattern.point_copies),
            ties: core::mem::take(&mut pattern.ties),
        }
    }

    /// The items of what was laid that `sketch` still holds: a copy deleted by hand is not deleted again.
    pub(super) fn still_in(self, sketch: Option<&SketchRec>) -> SketchItems {
        let Some(sketch) = sketch else { return SketchItems::default() };
        SketchItems {
            entities: self.copies.into_iter().filter(|c| sketch.entities.contains(*c)).collect(),
            points: self.point_copies.into_iter().filter(|p| sketch.points.contains(*p)).collect(),
            constraints: self.ties.into_iter().filter(|c| sketch.constraints.contains(*c)).collect(),
            ..SketchItems::default()
        }
    }
}
