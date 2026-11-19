//! The turn of a rectangle. A rectangle holds its own turn ([`super::draw::rect_own`]: a turn per side) until an angle
//! dimension is put on one of its sides: then the turns go, its shape is held by parallel and square sides
//! ([`super::draw::rect_free`]) and the dimension turns it; both held, the rectangle would be held twice over and the
//! dimension refused. When no angle dimension holds it any more, the rectangle takes its turn back at the turn it
//! stands at, so a dragged corner does not turn it. The horizontal and vertical dimensions of its whole sides are laid
//! along the sides whenever the sides may turn, or a rectangle turned 30 deg kept dimensions measuring along the axes.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimLabel, DistanceAxis, FigureRec, FigureShape, Id, LabelStand, LinePoints,
    RectAnchor, RectCorners, SketchPointRec, SketchRec, StoreEdit,
};
use qymcad_math::{Angle, Length, Point2};

use super::draw::{rect_free, rect_own};
use super::work::Work;

/// The four corners of a rectangle in order round it.
fn ring(corners: RectCorners) -> [Id<SketchPointRec>; 4] {
    [corners.first, corners.second, corners.third, corners.fourth]
}

/// Whether `line` runs between two neighbouring corners, either way.
fn is_side(corners: RectCorners, line: LinePoints) -> bool {
    let c = ring(corners);
    (0..4).any(|k| {
        let (a, b) = (c[k], c[(k + 1) % 4]);
        (line.start == a && line.end == b) || (line.start == b && line.end == a)
    })
}

/// The rectangles of the sketch, each with its frame's corners.
struct Rect {
    /// The figure.
    figure: Id<FigureRec>,
    /// Its corners.
    corners: RectCorners,
    /// Its centre.
    centre: Id<SketchPointRec>,
}

fn rects(sketch: &SketchRec) -> Vec<Rect> {
    sketch
        .figures
        .iter()
        .filter_map(|f| match &f.shape {
            FigureShape::Rectangle(frame) => Some(Rect { figure: f.id, corners: frame.corners, centre: frame.centre }),
            FigureShape::Polygon(_) | FigureShape::Slot => None,
        })
        .collect()
}

/// The own constraints of a figure of the kinds `pick` takes.
fn own_of(sketch: &SketchRec, figure: Id<FigureRec>, pick: fn(&ConstraintKind) -> bool) -> Vec<Id<ConstraintRec>> {
    sketch
        .figures
        .get(figure)
        .map(|f| f.own.iter().copied().filter(|c| sketch.constraints.get(*c).is_some_and(|c| pick(&c.kind))).collect())
        .unwrap_or_default()
}

fn is_turn(kind: &ConstraintKind) -> bool {
    matches!(kind, ConstraintKind::Orientation { .. })
}

fn is_shape(kind: &ConstraintKind) -> bool {
    matches!(kind, ConstraintKind::Parallel { .. } | ConstraintKind::Perpendicular { .. })
}

/// AN ANGLE DIMENSION ON A SIDE OF A RECTANGLE TAKES ITS TURN: asked with the dimension before it is laid, by the
/// check that judges it and by the write that lays it alike. Each rectangle a side of which `kind` measures, while it
/// holds its own turns, is held by parallel and square sides instead (the records of three of its turns given the
/// new kinds, the fourth taken away), and the axis dimensions of its whole sides are laid along them. Answers the
/// constraints taken away.
pub(super) fn give_turn(sketch: &mut SketchRec, kind: &ConstraintKind) -> Vec<Id<ConstraintRec>> {
    let ConstraintKind::AngleLines { first, second } = kind else {
        return Vec::new();
    };
    let mut removed = Vec::new();
    for rect in rects(sketch) {
        if !is_side(rect.corners, *first) && !is_side(rect.corners, *second) {
            continue;
        }
        let turns = own_of(sketch, rect.figure, is_turn);
        if turns.len() < 3 {
            continue;
        }
        let corners: BTreeSet<Id<SketchPointRec>> = ring(rect.corners).into_iter().collect();
        let along = axis_dims_of_whole_sides(sketch, &corners);
        {
            let mut constraints = StoreEdit::over(&mut sketch.constraints);
            for (id, shape) in turns.iter().zip(rect_free(rect.corners)) {
                if let Some(c) = constraints.get_mut(*id) {
                    c.kind = shape;
                }
            }
            for id in turns.iter().skip(3) {
                constraints.remove(*id);
                removed.push(*id);
            }
        }
        if let Some(f) = StoreEdit::over(&mut sketch.figures).get_mut(rect.figure) {
            f.own.retain(|c| !removed.contains(c));
        }
        lay_along(sketch, &along, Angle::radians(0.0));
    }
    removed
}

/// AFTER CONSTRAINTS ARE DELETED, every rectangle no angle dimension holds any more and that holds no turn of its own
/// takes its turn back, at the turn it stands at: its parallel and square sides are its turns again.
pub(super) fn take_turns_back(work: &mut Work<'_, '_>) -> Result<(), qymcad_doc::Refusal> {
    for rect in rects(&work.sketch) {
        if !own_of(&work.sketch, rect.figure, is_turn).is_empty() {
            continue;
        }
        let corners: BTreeSet<Id<SketchPointRec>> = ring(rect.corners).into_iter().collect();
        let angled = work.sketch.constraints.iter().any(|c| {
            let ConstraintKind::AngleLines { first, second } = c.kind else { return false };
            [first.start, first.end, second.start, second.end].iter().filter(|p| corners.contains(p)).count() >= 2
        });
        if angled {
            continue;
        }
        let (Some(a), Some(b)) = (work.at(rect.corners.first), work.at(rect.corners.second)) else { continue };
        let shapes = own_of(&work.sketch, rect.figure, is_shape);
        let turns: Vec<ConstraintKind> =
            rect_own(rect.corners, rect.centre, (b - a).heading()).into_iter().filter(is_turn).collect();
        let mut own_now: Vec<Id<ConstraintRec>> = Vec::new();
        {
            let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
            for (id, turn) in shapes.iter().zip(turns.iter()) {
                if let Some(c) = constraints.get_mut(*id) {
                    c.kind = turn.clone();
                    own_now.push(*id);
                }
            }
        }
        for turn in turns.into_iter().skip(own_now.len()) {
            own_now.push(work.constraint(turn)?);
        }
        if let Some(f) = StoreEdit::over(&mut work.sketch.figures).get_mut(rect.figure) {
            for id in own_now {
                if !f.own.contains(&id) {
                    f.own.push(id);
                }
            }
        }
    }
    Ok(())
}

/// THE HORIZONTAL AND VERTICAL DIMENSIONS OF WHOLE SIDES among `turning`: both ends among the points that turn, and
/// lying along the line between them (its run across the axis within a millionth of its length).
pub(super) fn axis_dims_of_whole_sides(
    sketch: &SketchRec,
    turning: &BTreeSet<Id<SketchPointRec>>,
) -> Vec<Id<ConstraintRec>> {
    let at = |id: Id<SketchPointRec>| sketch.point_at(id);
    sketch
        .constraints
        .iter()
        .filter_map(|c| {
            let ConstraintKind::Distance { first, second, axis } = c.kind else { return None };
            if axis == DistanceAxis::Aligned || !turning.contains(&first) || !turning.contains(&second) {
                return None;
            }
            let way = at(second)? - at(first)?;
            let across = if axis == DistanceAxis::Horizontal { way.y.abs() } else { way.x.abs() };
            let len = way.length();
            (len > LONG_ENOUGH && across <= ALONG * len).then_some(c.id)
        })
        .collect()
}

/// A side shorter than this has no way to lay a dimension along.
const LONG_ENOUGH: f64 = 1e-9;
/// The share of its length a side may run across the axis of its dimension and still lie along it.
const ALONG: f64 = 1e-6;

/// THE DIMENSIONS `dims` TURNED BY `by` WITH THEIR SIDES, LAID ALONG THEM: a horizontal or vertical dimension of a side
/// becomes one along the side, on the side of it it stood, as far from it - its offset turned with the side and read
/// across the side as it stands now. Asked after the points turned.
pub(super) fn lay_along(sketch: &mut SketchRec, dims: &[Id<ConstraintRec>], by: Angle) {
    let (sn, cs) = by.to_radians().sin_cos();
    let at = |s: &SketchRec, id: Id<SketchPointRec>| s.point_at(id);
    for id in dims {
        let Some(c) = sketch.constraints.get(*id) else { continue };
        let ConstraintKind::Distance { first, second, axis } = c.kind else { continue };
        let off = match c.dimension.as_ref().map(|d| d.label.stand) {
            Some(LabelStand::Off(off)) => off.mm,
            _ => 0.0,
        };
        let (Some(a), Some(b)) = (at(sketch, first), at(sketch, second)) else { continue };
        // where the dimension stood off its side: down the sheet is -y for a horizontal one, right +x for a vertical one;
        // turned with the side
        let stood =
            if axis == DistanceAxis::Horizontal { Point2 { x: 0.0, y: -off } } else { Point2 { x: off, y: 0.0 } };
        let (vx, vy) = (stood.x * cs - stood.y * sn, stood.x * sn + stood.y * cs);
        // a dimension along its line stands off it along the normal (dy, -dx) of its first end looking at its second
        let way = b - a;
        let len = way.length();
        if len < LONG_ENOUGH {
            continue;
        }
        let mut constraints = StoreEdit::over(&mut sketch.constraints);
        if let Some(c) = constraints.get_mut(*id) {
            c.kind = ConstraintKind::Distance { first, second, axis: DistanceAxis::Aligned };
            if let Some(d) = c.dimension.as_mut() {
                let off = (vx * way.y - vy * way.x) / len;
                let stand = if matches!(d.label.stand, LabelStand::Default) {
                    LabelStand::Default
                } else {
                    LabelStand::Off(Length::mm(off))
                };
                d.label = DimLabel { stand, along: d.label.along };
            }
        }
    }
}

/// THE CENTRE OF A RECTANGLE DRAWN BY ITS CORNERS FOLLOWS THE CORNERS: put on the middle of the diagonal before a
/// solve, where nothing but the rectangle names it. Left where it stood, it held the corners back - a side moved from
/// 20 to 30 came out at 28.9, the solve sharing the move between the corners and the centre. A centre a rectangle was
/// drawn from is its anchor and stays; a centre a constraint of its own names is solved with it.
pub(super) fn centres_to_middle(sketch: &mut SketchRec, named: &Named) {
    qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, sketch.figures.len());
    let mut moves = Vec::new();
    for figure in sketch.figures.iter() {
        let FigureShape::Rectangle(frame) = &figure.shape else { continue };
        if frame.anchor == RectAnchor::Centre {
            continue;
        }
        let naming = named.by_point.get(&frame.centre).map_or(0, Vec::len);
        let (Some(a), Some(c)) = (sketch.points.get(frame.corners.first), sketch.points.get(frame.corners.third))
        else {
            continue;
        };
        if naming == 1 {
            moves.push(PointMove { point: frame.centre, to: a.at.lerp(c.at, 0.5) });
        }
    }
    let mut points = StoreEdit::over(&mut sketch.points);
    for PointMove { point, to } in moves {
        if let Some(p) = points.get_mut(point) {
            p.at = to;
        }
    }
}

/// The constraints naming each point, each constraint once, read in one pass over the constraints. Asked of every
/// constraint for every rectangle, it made a frame of a drag in a grid of 2 048 rectangles cost 1 s of its 1.7 s.
/// Empty for a sketch with no figure, which never asks. The settle of a sketch reads it once for the centres of its
/// rectangles and for the points held for a size: the points a constraint names are the same before and after the
/// touchings are followed, which write only where a touching stands.
pub(super) fn naming(sketch: &SketchRec) -> Named {
    let mut out: BTreeMap<Id<SketchPointRec>, Vec<Id<ConstraintRec>>> = BTreeMap::new();
    if sketch.figures.is_empty() {
        return Named { by_point: out };
    }
    qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, sketch.constraints.len());
    for constraint in sketch.constraints.iter() {
        let mut points: Vec<Id<SketchPointRec>> = Vec::new();
        constraint.kind.each_point(&mut |p| {
            if !points.contains(&p) {
                points.push(p);
            }
        });
        for point in points {
            out.entry(point).or_default().push(constraint.id);
        }
    }
    Named { by_point: out }
}

/// The constraints naming each point of a sketch ([`naming`]).
pub(super) struct Named {
    by_point: BTreeMap<Id<SketchPointRec>, Vec<Id<ConstraintRec>>>,
}

/// A point and where it goes.
pub(super) struct PointMove {
    pub(super) point: Id<SketchPointRec>,
    pub(super) to: Point2,
}

/// A RECTANGLE CHANGES ITS SIZE FROM WHERE IT WAS DRAWN: the points a solve holds still, where the sketch solves with
/// them held - the centre of a rectangle drawn from its centre, the first corner of one drawn by its corners. The solve
/// alone spreads a change over every point it may move, so a width typed grew a rectangle about wherever the least
/// travel lay. A corner the edit moved alone (a drag) holds the corner across from it instead, or the centre where
/// something else holds the centre; a centre the edit moved holds nothing, the rectangle goes with it. `before` is the
/// sketch as the edit found it; `led` the point a drag leads, moved by the pointer though it still stands where it was.
pub(super) fn held_for_size(
    sketch: &SketchRec,
    before: Option<&SketchRec>,
    led: Option<Id<SketchPointRec>>,
    named: &Named,
) -> Vec<Id<SketchPointRec>> {
    let moved = |p: Id<SketchPointRec>| {
        if led == Some(p) {
            return true;
        }
        let now = sketch.point_at(p);
        let was = before.and_then(|b| b.points.get(p)).map(|q| q.at);
        matches!((now, was), (Some(n), Some(w)) if n.distance(w) > qymcad_math::tol::SAME_POINT.mm)
    };
    let mut held = Vec::new();
    qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, sketch.figures.len());
    for figure in sketch.figures.iter() {
        let FigureShape::Rectangle(frame) = &figure.shape else { continue };
        if moved(frame.centre) && frame.anchor == RectAnchor::Centre {
            continue;
        }
        let corners = ring(frame.corners);
        let dragged: Vec<usize> = (0..4).filter(|k| moved(corners[*k])).collect();
        let centre_held =
            named.by_point.get(&frame.centre).is_some_and(|by| by.iter().any(|c| !figure.own.contains(c)));
        let point = match (frame.anchor, dragged.as_slice()) {
            (RectAnchor::Centre, _) => frame.centre,
            (RectAnchor::Corner(_), [_]) if centre_held => frame.centre,
            (RectAnchor::Corner(_), [k]) => corners[(k + 2) % 4],
            (RectAnchor::Corner(c), _) => c,
        };
        if sketch.points.contains(point) {
            held.push(point);
        }
    }
    held
}
