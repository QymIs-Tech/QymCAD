//! Curves copied, moved, turned, scaled and mirrored, and the patterns of curves. A copy is made shape for shape
//! ([`copied_kind`]): every point of the source gets one point of the copy, shared among the copied curves as the
//! source shares it, so a copied rectangle stays closed; an arc taken through a mirror runs the other way; the
//! constraints that tie only copied points come along. A move changes the points in place and lets go of the ties
//! between what moves and what stays ([`super::carry::ties_to_what_stays`]): a shape drawn on the origin and moved by
//! the tool leaves it, the curves standing on a point of the frame given a point of their own there, since the frame
//! never moves. Reported behaviour: a circle drawn at zero could not be moved away from the origin.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_curve2::Map2;
use qymcad_doc::{
    AnyId, ArriveTangent, Axis2, CircularPattern, ConstraintKind, ConstraintRec, DimMode, Dimension, DimensionKind,
    DimensionValue, DistanceAxis, Edit, EllipseSpan, EntityKind, EntityRec, FigureRec, FigureShape, Id, IdMap, IdMove,
    LabelStand, LeaveTangent, LinearPattern, PatternField, PatternKind, PatternNumber, PatternRec, PatternRow, Record,
    Refusal, RowDirection, RowFrom, SketchItem, SketchItemValue, SketchPointRec, SplineNode, StoreEdit, Turning, Value,
    ValueInput, ValueKey, set_value,
};
use qymcad_math::{Angle, Handedness, Length, Point2, Vec2, tol};

use super::carry::ties_to_what_stays;
use super::geometry::axes;
use super::work::Work;
use crate::{
    Applied, ItemTransform, MirrorAbout, MirrorItems, PatternAt, PatternLayout, SketchPattern, Specs, TransformItems,
};

mod moved;
use moved::{leave_the_frame, lift, moved_points, take_tangents, turn_sides};
pub(super) use moved::{measures_a_length, move_points};

mod scaled;
use scaled::{Scaled, Scaling, TypedLength, write_lengths};

mod pattern;
pub(crate) use pattern::rows_let_go;
pub(super) use pattern::{delete_pattern, pattern};

pub(super) mod points;
mod transform;

pub(super) use transform::transform;

/// The copy of a curve's shape: each of its points taken through `points` (made at the image of the source point
/// through `map`, or at the same place when there is no map, the first time it is met), an arc through a mirror run
/// the other way, the tangents of a spline taken through the map.
pub(super) fn copied_kind(
    work: &mut Work<'_, '_>,
    kind: &EntityKind,
    points: &mut BTreeMap<Id<SketchPointRec>, Id<SketchPointRec>>,
    map: Option<Map2>,
) -> Result<EntityKind, Refusal> {
    let mut copy = kind.clone();
    for point in kind.points() {
        if points.contains_key(&point) {
            continue;
        }
        let at = work.at(point).unwrap_or(Point2::ORIGIN);
        let image = map.map_or(at, |m| m.point(at));
        let made = work.point(image)?;
        points.insert(point, made);
    }
    let to = |p: &mut Id<SketchPointRec>, points: &BTreeMap<Id<SketchPointRec>, Id<SketchPointRec>>| {
        if let Some(q) = points.get(p) {
            *p = *q;
        }
    };
    let flipped = map.is_some_and(|m| m.handedness() == Handedness::Mirrored);
    match &mut copy {
        EntityKind::Line(line) => {
            to(&mut line.start, points);
            to(&mut line.end, points);
        }
        EntityKind::Arc(arc) => {
            to(&mut arc.centre, points);
            to(&mut arc.start, points);
            to(&mut arc.end, points);
            if flipped {
                arc.turning = reverse(arc.turning);
            }
        }
        EntityKind::Circle { centre, .. } => to(centre, points),
        EntityKind::Ellipse { frame, span, values } => {
            to(&mut frame.centre, points);
            to(&mut frame.major, points);
            to(&mut frame.minor, points);
            if let Some(EllipseSpan { from, to: end, .. }) = span {
                to(from, points);
                to(end, points);
            }
            // The typed sizes stay with the source: the copy is held by its points.
            **values = qymcad_doc::EllipseValues { width: None, height: None, turn: None };
        }
        EntityKind::Spline { nodes, .. } => {
            for node in nodes {
                to(&mut node.point, points);
                if let Some(m) = map {
                    carry_tangents(node, &|v| m.vector(v));
                }
            }
        }
    }
    Ok(copy)
}

/// The tangents given to `node` taken through `how`: they stand in the axes of the sketch, not on its points, so what
/// turns or scales the points of a spline takes them along. An automatic one follows the nodes by itself.
pub(super) fn carry_tangents(node: &mut SplineNode, how: &dyn Fn(Vec2) -> Vec2) {
    if let ArriveTangent::Given(v) = node.arrive {
        node.arrive = ArriveTangent::Given(how(v));
    }
    if let LeaveTangent::Given(v) = node.leave {
        node.leave = LeaveTangent::Given(how(v));
    }
}

/// The other way round.
fn reverse(turning: Turning) -> Turning {
    match turning {
        Turning::CounterClockwise => Turning::Clockwise,
        Turning::Clockwise => Turning::CounterClockwise,
    }
}

/// What a copy carries of the constraints among what it copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Carry {
    /// Every constraint and dimension among the copied points but a pin: a copy keeps its shape and its sizes, not
    /// its anchor nor its ties to what is not copied.
    Internal,
    /// Every constraint and dimension among the copied points but a pin, and but an angle of three points through a
    /// mirror, which turns its sense: what a mirror and a pattern carry, so a copy keeps the ties and the sizes of its
    /// source (a level line stays level, two equal lines stay equal) and nothing of its ties to what is not copied.
    /// Reported behaviour: a mirror and a pattern carried no constraints. The released ones carried only the ties of
    /// the figures taken whole and the dimensions.
    Own,
    /// Nothing: the images are held to their source by the mirror's own ties ([`held_by_the_mirror`]), which every
    /// tie of the source carried would repeat.
    Nothing,
}

/// A FIGURE COPIED IS A FIGURE: the figures of the sketch taken whole by `entities` (a rectangle by its four sides,
/// any other figure by all of its curves), each carried with its record, its points beyond its curves (the centre of
/// a rectangle) and its other curves (the diagonals of a rectangle drawn from its centre). Copied as plain curves, a
/// mirrored rectangle fell apart under a dragged corner and a copied polygon had nothing holding its corners on its
/// circle.
fn wholes(sketch: &qymcad_doc::SketchRec, entities: &[Id<EntityRec>]) -> Vec<FigureRec> {
    sketch
        .figures
        .iter()
        .filter(|f| match &f.shape {
            FigureShape::Rectangle(frame) => {
                let s = frame.sides;
                [s.first, s.second, s.third, s.fourth].iter().all(|e| entities.contains(e))
            }
            FigureShape::Polygon(_) | FigureShape::Slot => {
                !f.curves.is_empty() && f.curves.iter().all(|e| entities.contains(e))
            }
        })
        .cloned()
        .collect()
}

/// Copies the curves `entities` through `map`, with the figures they take whole and the constraints `carry` says; a
/// copied point that lands on its own source (a point on a mirror line) is the source point itself, so a mirrored half
/// joins its source. Answers the copies of the curves asked and of the curves the figures taken whole carry.
pub(super) fn copy_through(
    work: &mut Work<'_, '_>,
    entities: &[Id<EntityRec>],
    copy: Copying,
) -> Result<Copied, Refusal> {
    let Copying { map, .. } = copy;
    let whole = wholes(&work.sketch, entities);
    let taken = taken_with(entities, &whole);
    let sources = source_points(&work.sketch, &taken, &whole);
    let mut points: BTreeMap<Id<SketchPointRec>, Id<SketchPointRec>> = BTreeMap::new();
    for point in &sources {
        if let Some(at) = work.at(*point)
            && map.point(at).distance(at) <= tol::SAME_POINT.mm
        {
            points.insert(*point, *point);
        }
    }
    let mut ids = IdMap::default();
    let mut made = Vec::with_capacity(taken.len());
    for entity in &taken {
        let Some(source) = work.sketch.entities.get(*entity).cloned() else {
            continue;
        };
        let kind = copied_kind(work, &source.kind, &mut points, Some(map))?;
        let id = work.entity(kind, source.usage)?;
        ids.insert(IdMove { from: *entity, to: id });
        made.push(id);
    }
    for point in &sources {
        if !points.contains_key(point)
            && let Some(at) = work.at(*point)
        {
            let image = work.point(map.point(at))?;
            points.insert(*point, image);
        }
    }
    for (from, to) in &points {
        ids.insert(IdMove { from: *from, to: *to });
    }
    let own: BTreeSet<Id<ConstraintRec>> = whole.iter().flat_map(|f| f.own.iter().copied()).collect();
    let chosen = ties_inside(&work.sketch, &sources, &own, copy);
    let mut copied_own = Vec::new();
    let mut ties = Vec::new();
    for source in chosen {
        let Some(placed) = placed_through(work, &source, map) else { continue };
        let mut record = ConstraintRec { id: source.id, kind: placed.kind, dimension: placed.dimension };
        record.remap(&ids);
        let mut moved = false;
        source.kind.each_point(&mut |p| moved |= points.get(&p).is_some_and(|q| *q != p));
        if !moved {
            continue;
        }
        let Some(kind) = carried(record.kind, map) else { continue };
        let id = work.constraint_with(kind, record.dimension)?;
        if own.contains(&source.id) {
            copied_own.push(IdMove { from: source.id, to: id });
        } else {
            ties.push(id);
        }
    }
    for step in copied_own {
        ids.insert(step);
    }
    copy_figures(work, &whole, &ids)?;
    Ok(Copied { made, points, ties })
}

/// The curves asked and the curves of the figures they take whole, each once, the asked first.
fn taken_with(entities: &[Id<EntityRec>], whole: &[FigureRec]) -> Vec<Id<EntityRec>> {
    let mut taken: Vec<Id<EntityRec>> = entities.to_vec();
    for figure in whole {
        for curve in &figure.curves {
            if !taken.contains(curve) {
                taken.push(*curve);
            }
        }
    }
    taken
}

/// The points of the curves taken, and the centre of each rectangle taken whole.
fn source_points(
    sketch: &qymcad_doc::SketchRec,
    taken: &[Id<EntityRec>],
    whole: &[FigureRec],
) -> BTreeSet<Id<SketchPointRec>> {
    let mut sources: BTreeSet<Id<SketchPointRec>> =
        taken.iter().filter_map(|e| sketch.entities.get(*e)).flat_map(|e| e.kind.points()).collect();
    sources.extend(whole.iter().filter_map(|f| match &f.shape {
        FigureShape::Rectangle(frame) => Some(frame.centre),
        FigureShape::Polygon(_) | FigureShape::Slot => None,
    }));
    sources
}

/// The constraints standing wholly on the points copied, not fixes, that the copy carries: all of them, or the own
/// ties of the figures taken and every one but an angle a mirror would turn, or none.
fn ties_inside(
    sketch: &qymcad_doc::SketchRec,
    sources: &BTreeSet<Id<SketchPointRec>>,
    own: &BTreeSet<Id<ConstraintRec>>,
    copy: Copying,
) -> Vec<ConstraintRec> {
    let flips = copy.map.handedness() == Handedness::Mirrored;
    sketch
        .constraints
        .iter()
        .filter(|c| !matches!(c.kind, ConstraintKind::Fixed { .. }))
        .filter(|c| {
            let mut inside = true;
            let mut any = false;
            c.kind.each_point(&mut |p| {
                inside &= sources.contains(&p);
                any = true;
            });
            any && inside
        })
        .filter(|c| match copy.carry {
            Carry::Internal => true,
            Carry::Own => own.contains(&c.id) || !(flips && matches!(c.kind, ConstraintKind::Angle { .. })),
            Carry::Nothing => false,
        })
        .cloned()
        .collect()
}

/// The figures taken whole laid again under the copy, their points, curves and own ties those of the copy.
fn copy_figures(work: &mut Work<'_, '_>, whole: &[FigureRec], ids: &IdMap) -> Result<(), Refusal> {
    for figure in whole {
        let mut copy = figure.clone();
        copy.remap(ids);
        copy.own.retain(|c| !figure.own.contains(c));
        // the turn a polygon holds stays with the source, as the typed sizes of an ellipse do: the copy is held by its
        // ties to it, and a turn carried over would argue with an image turned the other way (a mirror)
        if let FigureShape::Polygon(frame) = &mut copy.shape {
            frame.turn = None;
        }
        copy.id = work.edit.new_id();
        let id = copy.id;
        StoreEdit::over(&mut work.sketch.figures).insert(copy)?;
        work.made(AnyId::Figure(id));
    }
    Ok(())
}

/// THE TIES OF THE IMAGES OF ROUND CURVES TO THE RADII OF THEIR SOURCES: each of `centres` whose image `images` gives
/// is tied equal in radius to it; a centre the map leaves in place is its own image and is tied to nothing. What a
/// mirror and a pattern lay on their copies.
pub(super) fn radius_ties(
    centres: &[Id<SketchPointRec>],
    images: &BTreeMap<Id<SketchPointRec>, Id<SketchPointRec>>,
) -> Vec<ConstraintKind> {
    centres
        .iter()
        .filter_map(|centre| {
            let image = images.get(centre).copied().filter(|image| image != centre)?;
            Some(ConstraintKind::EqualRadius { first_centre: *centre, second_centre: image })
        })
        .collect()
}

/// What a copy through a map made: the curves, and the image of every point of the source (a point the map leaves in
/// place is its own image).
pub(super) struct Copied {
    /// The curves made.
    pub(super) made: Vec<Id<EntityRec>>,
    /// Every point of the source and its image.
    pub(super) points: BTreeMap<Id<SketchPointRec>, Id<SketchPointRec>>,
    /// The ties carried onto the copy that no figure copied holds as its own.
    pub(super) ties: Vec<Id<ConstraintRec>>,
}

/// A copy through a map: the map, and what it carries of the constraints.
#[derive(Clone, Copy)]
pub(super) struct Copying {
    /// The map the copy is laid through.
    pub(super) map: Map2,
    /// What it carries of the constraints.
    pub(super) carry: Carry,
}

/// A constraint as a copy holds it before its points are taken to the copy's: its kind and its dimension.
struct Placed {
    /// What it ties.
    kind: ConstraintKind,
    /// Its dimension, its label taken through the map.
    dimension: Option<Dimension>,
}

/// A level or upright distance as the map meets it: its points, its axis, and the offset its label stands at.
#[derive(Clone, Copy)]
struct AxisDistance {
    first: Id<SketchPointRec>,
    second: Id<SketchPointRec>,
    axis: DistanceAxis,
    off: f64,
}

/// Where the map takes a level or upright distance: its axis and its label's offset.
#[derive(Clone, Copy)]
struct AxisStood {
    axis: DistanceAxis,
    off: f64,
}

/// A level or upright distance through `map`: kept, swapped where the map swaps the axes, made aligned where it turns
/// them aslant and its points stood level (or upright); `None` where it measured across a slant.
fn axis_through(work: &Work<'_, '_>, map: Map2, at: AxisDistance) -> Option<AxisStood> {
    let x = map.vector(Vec2 { x: 1.0, y: 0.0 });
    let level = at.axis == DistanceAxis::Horizontal;
    let stood = |off: f64| if level { Vec2 { x: 0.0, y: -off } } else { Vec2 { x: off, y: 0.0 } };
    let v = map.vector(stood(at.off));
    if x.y.abs() < AXIS_KEPT {
        return Some(AxisStood { axis: at.axis, off: if level { -v.y } else { v.x } });
    }
    if x.x.abs() < AXIS_KEPT {
        let axis = if level { DistanceAxis::Vertical } else { DistanceAxis::Horizontal };
        return Some(AxisStood { axis, off: if level { v.x } else { -v.y } });
    }
    let way = work.at(at.second)? - work.at(at.first)?;
    let len = way.length().max(LONG_ENOUGH);
    let across = if level { way.y.abs() } else { way.x.abs() };
    if across > AXIS_KEPT * len {
        return None;
    }
    let u = map.vector(way * (1.0 / len));
    Some(AxisStood { axis: DistanceAxis::Aligned, off: v.x * u.y - v.y * u.x })
}

/// A DIMENSION STANDING WHERE THE MAP TAKES IT: laid outside the source, it stands outside the copy. An aligned length
/// stands off the way from its first point to its second, which a mirror turns over; a level one stands up or down
/// and an upright one left or right, through the map - a quarter turn makes a level one upright, a turn of any other
/// angle an aligned one where its points stood level (or upright), and leaves out one that measured across a slant;
/// a radius or a diameter by the direction of its leader. Reported behaviour: the width and height of a mirrored
/// rectangle stood inside it where those of the source stood outside. `None` for a dimension the copy cannot keep.
fn placed_through(work: &Work<'_, '_>, source: &ConstraintRec, map: Map2) -> Option<Placed> {
    let mut kind = source.kind.clone();
    let Some(mut dimension) = source.dimension.clone() else {
        return Some(Placed { kind, dimension: None });
    };
    let flip = if map.handedness() == Handedness::Mirrored { -1.0 } else { 1.0 };
    let off = match dimension.label.stand {
        LabelStand::Off(off) => Some(off.mm),
        LabelStand::Default | LabelStand::Toward(_) => None,
    };
    match &mut kind {
        ConstraintKind::Distance { first, second, axis } if *axis != DistanceAxis::Aligned => {
            let at = AxisDistance { first: *first, second: *second, axis: *axis, off: off.unwrap_or(0.0) };
            let stood = axis_through(work, map, at)?;
            *axis = stood.axis;
            if off.is_some() {
                dimension.label.stand = LabelStand::Off(Length::mm(stood.off));
            }
        }
        ConstraintKind::Distance { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. } => {
            if let Some(off) = off {
                dimension.label.stand = LabelStand::Off(Length::mm(off * flip));
            }
        }
        ConstraintKind::Diameter { .. } => {
            if let LabelStand::Toward(angle) = dimension.label.stand {
                let way = map.vector(Vec2::at_heading(angle));
                dimension.label.stand = LabelStand::Toward(way.heading());
            }
        }
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Horizontal { .. }
        | ConstraintKind::Vertical { .. }
        | ConstraintKind::Orientation { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Parallel { .. }
        | ConstraintKind::Perpendicular { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::Collinear { .. }
        | ConstraintKind::Midpoint { .. }
        | ConstraintKind::MidpointOnArc { .. }
        | ConstraintKind::Tangent { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::Symmetric { .. }
        | ConstraintKind::PointOnLine { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::PointOnCircle { .. }
        | ConstraintKind::PointOnEllipse { .. }
        | ConstraintKind::PointOnCurve { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::ArcLength { .. } => {}
    }
    Some(Placed { kind, dimension: Some(dimension) })
}

/// How near zero a component of the map's image of the X axis is for the map to keep the axes (or swap them).
const AXIS_KEPT: f64 = 1e-9;
/// The shortest run between two points a direction is read off.
const LONG_ENOUGH: f64 = 1e-12;

/// A constraint carried through a map: the held turn of a side turned with the map; a horizontal or vertical tie kept
/// where the map keeps the axes, swapped where it swaps them, and dropped where it turns them aslant; the side of the
/// line a point is measured from turned over by a mirror, which takes the point to the other side of the copied line.
fn carried(kind: ConstraintKind, map: Map2) -> Option<ConstraintKind> {
    let x = map.vector(Vec2 { x: 1.0, y: 0.0 });
    let along = x.y.abs() <= tol::DIRECTION;
    let across = x.x.abs() <= tol::DIRECTION;
    match kind {
        ConstraintKind::Orientation { side, turn } => {
            let way = map.vector(Vec2::at_heading(turn));
            Some(ConstraintKind::Orientation { side, turn: way.heading() })
        }
        ConstraintKind::Horizontal { first, second } if along => Some(ConstraintKind::Horizontal { first, second }),
        ConstraintKind::Horizontal { first, second } if across => Some(ConstraintKind::Vertical { first, second }),
        ConstraintKind::Vertical { first, second } if along => Some(ConstraintKind::Vertical { first, second }),
        ConstraintKind::Vertical { first, second } if across => Some(ConstraintKind::Horizontal { first, second }),
        ConstraintKind::Horizontal { .. } | ConstraintKind::Vertical { .. } => None,
        ConstraintKind::DistancePL { point, line, side } => {
            let side = match map.handedness() {
                Handedness::Kept => side,
                Handedness::Mirrored => side.other(),
            };
            Some(ConstraintKind::DistancePL { point, line, side })
        }
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Distance { .. }
        | ConstraintKind::Parallel { .. }
        | ConstraintKind::Perpendicular { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::Collinear { .. }
        | ConstraintKind::Midpoint { .. }
        | ConstraintKind::MidpointOnArc { .. }
        | ConstraintKind::Tangent { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::Symmetric { .. }
        | ConstraintKind::PointOnLine { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::PointOnCircle { .. }
        | ConstraintKind::PointOnEllipse { .. }
        | ConstraintKind::PointOnCurve { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => Some(kind),
    }
}

/// The map of a mirror request.
pub(super) fn mirror_map(work: &Work<'_, '_>, about: MirrorAbout) -> Option<Map2> {
    match about {
        MirrorAbout::Line(entity) => match work.sketch.entities.get(entity).map(|e| &e.kind) {
            Some(EntityKind::Line(line)) => Map2::mirror(work.sketch.segment(*line)?),
            Some(
                EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. },
            )
            | None => None,
        },
        MirrorAbout::Axis(axis) => {
            let [x, y] = axes(&work.sketch);
            let line = match axis {
                Axis2::X => x,
                Axis2::Y => y,
            };
            Map2::mirror(work.sketch.segment(line)?)
        }
        MirrorAbout::Point(point) => Some(Map2::turn(work.at(point)?, Angle::HALF_TURN)),
    }
}

/// Mirrors curves and points standing alone: copies of them through the mirror, kept with what they reflect and what
/// about in a record of the mirror ([`PatternKind::Mirror`]), so a double click on a copy reopens it. A mirror reopened
/// lets its old copies go first and lays the new ones under its record.
pub(super) fn mirror(edit: &mut Edit<'_>, op: &MirrorItems) -> Result<Applied, Refusal> {
    let dropped = old_copies_dropped(edit, op)?;
    let mut work = Work::open(edit, op.sketch)?;
    let map = mirror_map(&work, op.about).ok_or_else(|| super::refusals::mirror_about(op.about))?;
    let copied = copy_through(&mut work, &op.entities, Copying { map, carry: Carry::Nothing })?;
    // a whole circle's radius is a number of its own the symmetry of its centre does not hold: its image is held to
    // the same radius (an arc's is held by its ends and its centre)
    let circles = circle_centres(&work, &op.entities);
    for tie in radius_ties(&circles, &copied.points) {
        work.constraint(tie)?;
    }
    // the images are laid for the points that stand in the sketch alone, in their order: paired with those, not with
    // every point asked, a point not in the sketch shifts no pair
    let standing: Vec<Id<SketchPointRec>> = op.points.iter().copied().filter(|p| work.at(*p).is_some()).collect();
    let alone = points::images(&mut work, &standing, map)?;
    let mut record = PatternRec {
        id: op.mirror.unwrap_or_else(|| work.edit.new_id()),
        source: op.entities.clone(),
        kind: PatternKind::Mirror(op.about),
        copies: copied.made,
        points: standing.clone(),
        point_copies: alone.clone(),
        ties: Vec::new(),
        images: Vec::new(),
    };
    let pairs: Vec<Pair> = copied
        .points
        .into_iter()
        .chain(standing.into_iter().zip(alone))
        .map(|(source, image)| Pair { source, image })
        .collect();
    record.ties = tie_to_sources(&mut work, op.about, &pairs)?;
    keep_record(&mut work, record)?;
    let applied = work.close()?;
    Ok(joined(dropped, applied))
}

/// The copies a reopened mirror laid, let go first; `None` for a new mirror.
fn old_copies_dropped(edit: &mut Edit<'_>, op: &MirrorItems) -> Result<Option<Applied>, Refusal> {
    let Some(pattern) = op.mirror else { return Ok(None) };
    let dropped = super::counts::drop_laid(edit, PatternAt { sketch: op.sketch, pattern })?
        .ok_or_else(|| Refusal::gone(AnyId::Pattern(pattern)))?;
    Ok(Some(dropped))
}

/// The centres of the whole circles among `entities`.
fn circle_centres(work: &Work<'_, '_>, entities: &[Id<EntityRec>]) -> Vec<Id<SketchPointRec>> {
    entities
        .iter()
        .filter_map(|e| match work.sketch.entities.get(*e).map(|e| &e.kind) {
            Some(EntityKind::Circle { centre, .. }) => Some(*centre),
            Some(_) | None => None,
        })
        .collect()
}

/// Each image held to its source by the mirror's tie; the ties that name no copy (a point the mirror leaves on its
/// line), which the record takes away itself.
fn tie_to_sources(
    work: &mut Work<'_, '_>,
    about: MirrorAbout,
    pairs: &[Pair],
) -> Result<Vec<Id<ConstraintRec>>, Refusal> {
    let mut own = Vec::new();
    for pair in pairs {
        if let Some(kind) = held_by_the_mirror(work, about, *pair) {
            let names_no_copy = pair.source == pair.image;
            let tie = work.constraint(kind)?;
            if names_no_copy {
                own.push(tie);
            }
        }
    }
    Ok(own)
}

/// The mirror's record written over its old one, or added and named made.
fn keep_record(work: &mut Work<'_, '_>, record: PatternRec) -> Result<(), Refusal> {
    let mut patterns = StoreEdit::over(&mut work.sketch.patterns);
    if let Some(kept) = patterns.get_mut(record.id) {
        *kept = record;
    } else {
        let id = record.id;
        patterns.insert(record)?;
        work.made(AnyId::Pattern(id));
    }
    Ok(())
}

/// What the drop of the old copies applied, joined with what the mirror applied.
fn joined(dropped: Option<Applied>, applied: Applied) -> Applied {
    match dropped {
        Some(mut dropped) => {
            dropped.absorb(applied);
            dropped
        }
        None => applied,
    }
}

/// A point of the source and its image through a mirror.
#[derive(Clone, Copy)]
struct Pair {
    source: Id<SketchPointRec>,
    image: Id<SketchPointRec>,
}

/// THE TIE THAT HOLDS AN IMAGE OF A MIRROR TO ITS SOURCE, so the copy follows when the source is edited, as pro CAD's
/// mirror lays it: the two points symmetric about the line or the axis, the point the mirror leaves on its line held
/// there, the two points about a point with it at their middle. Reported behaviour: the mirror laid no symmetry, and
/// an edit of the source left its image where it was.
fn held_by_the_mirror(work: &Work<'_, '_>, about: MirrorAbout, pair: Pair) -> Option<ConstraintKind> {
    let Pair { source, image } = pair;
    let axis = match about {
        MirrorAbout::Line(line) => match work.sketch.entities.get(line).map(|e| &e.kind) {
            Some(EntityKind::Line(points)) => Some(*points),
            Some(_) | None => None,
        },
        MirrorAbout::Axis(axis) => {
            let [x, y] = axes(&work.sketch);
            Some(match axis {
                Axis2::X => x,
                Axis2::Y => y,
            })
        }
        MirrorAbout::Point(_) => None,
    };
    match (about, axis) {
        (MirrorAbout::Point(centre), _) if source != image => {
            Some(ConstraintKind::Midpoint { point: centre, of: qymcad_doc::LinePoints { start: source, end: image } })
        }
        (_, Some(axis)) if source != image => Some(ConstraintKind::Symmetric { first: source, second: image, axis }),
        (_, Some(axis)) if source != axis.start && source != axis.end => {
            Some(ConstraintKind::PointOnLine { point: source, line: axis })
        }
        (MirrorAbout::Line(_) | MirrorAbout::Axis(_) | MirrorAbout::Point(_), _) => None,
    }
}
