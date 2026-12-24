//! What a move, a turn or a scale takes and how: the frame left behind, the points taken and the points standing on no
//! curve going with them, the sides turned, the circles and the dimensions scaled.

use super::{
    Angle, AnyId, Applied, BTreeMap, BTreeSet, ConstraintKind, ConstraintRec, DimMode, Dimension, Edit, EntityKind,
    EntityRec, FigureShape, Id, IdMap, IdMove, Length, Map2, Point2, Record, Refusal, SketchPointRec, StoreEdit,
    ValueInput, Vec2, Work, carry_tangents, tol,
};

/// A scale about a point.
#[derive(Clone, Copy)]
pub(super) struct Scaling {
    /// The point that stays.
    pub(super) about: Point2,
    /// The factor.
    pub(super) factor: f64,
}

/// [`leave_the_frame`] for a scale: a point of the frame other than the point scaled about is taken elsewhere.
pub(super) fn leave_the_frame_scaled(
    work: &mut Work<'_, '_>,
    entities: &[Id<EntityRec>],
    scaling: Scaling,
) -> Result<(), Refusal> {
    let Scaling { about, factor } = scaling;
    let goes = |at: Point2| (about + (at - about) * factor).distance(at) > tol::SAME_POINT.mm;
    detach(work, entities, &goes)
}

/// Gives each of the curves `entities` that stands on a point of the sketch's frame a point of its own there, where
/// the map takes that point elsewhere: the frame never moves, so a shape drawn on the origin and moved by the tool
/// leaves the origin instead of being torn at it. The ties of the shape that named the frame point with its own points
/// only name its own point now; the ties to the frame itself (a pin, a tie to an axis) stay on the frame and are let go
/// of by the move ([`ties_to_what_stays`]). No coincidence with the origin is kept: the person asked for the shape to
/// leave it. Reported behaviour: a circle drawn at zero could not be moved away from the origin.
pub(super) fn leave_the_frame(work: &mut Work<'_, '_>, entities: &[Id<EntityRec>], map: Map2) -> Result<(), Refusal> {
    let goes = |at: Point2| map.point(at).distance(at) > tol::SAME_POINT.mm;
    detach(work, entities, &goes)
}

/// Gives the curves `entities` a point of their own in place of every frame point they stand on that `goes` says the
/// transform takes elsewhere.
fn detach(work: &mut Work<'_, '_>, entities: &[Id<EntityRec>], goes: &dyn Fn(Point2) -> bool) -> Result<(), Refusal> {
    let on_frame: BTreeSet<Id<SketchPointRec>> = entities
        .iter()
        .filter_map(|e| work.sketch.entities.get(*e))
        .flat_map(|e| e.kind.points())
        .filter(|p| work.sketch.frame.holds(*p))
        .collect();
    for point in on_frame {
        let Some(at) = work.at(point).filter(|at| goes(*at)) else {
            continue;
        };
        let own = work.point(at)?;
        let mut map = IdMap::default();
        map.insert(IdMove { from: point, to: own });
        {
            let mut store = StoreEdit::over(&mut work.sketch.entities);
            for entity in entities {
                if let Some(e) = store.get_mut(*entity) {
                    e.remap(&map);
                }
            }
        }
        let shape: BTreeSet<Id<SketchPointRec>> =
            entities.iter().filter_map(|e| work.sketch.entities.get(*e)).flat_map(|e| e.kind.points()).collect();
        let own_ties: Vec<_> = work
            .sketch
            .constraints
            .iter()
            .filter(|c| !matches!(c.kind, ConstraintKind::Fixed { .. }))
            .filter(|c| {
                let mut names = false;
                let mut inside = true;
                c.kind.each_point(&mut |p| {
                    names |= p == point;
                    inside &= p == point || shape.contains(&p);
                });
                names && inside
            })
            .map(|c| c.id)
            .collect();
        let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
        for id in own_ties {
            if let Some(c) = constraints.get_mut(id) {
                c.remap(&map);
            }
        }
    }
    Ok(())
}

/// THE POINTS A MOVE, A TURN OR A SCALE TAKES: the points the curves stand on, the held points left out (the frame, the
/// points a person pinned, the points a projection or an offset lays - [`super::super::translate::held_points`]); the
/// points of a curve not taken whose two ends both go; the points standing on no curve that go with them
/// ([`kept_points_going`]); and the centre of every rectangle whose four corners are among them: a rectangle moves as
/// one shape. Left behind, its centre held the middle of the diagonal back, and a rectangle moved by 5 came out moved
/// by 4. A pinned point stays where it was pinned and holds what it ties, as the released sketch held it (`movable_of`
/// left out its `held_points`), and the step says the shape was held.
pub(super) fn moved_points(sketch: &qymcad_doc::SketchRec, entities: &[Id<EntityRec>]) -> BTreeSet<Id<SketchPointRec>> {
    let held = super::super::translate::held_points(sketch);
    let mut moved: BTreeSet<Id<SketchPointRec>> = entities
        .iter()
        .filter_map(|e| sketch.entities.get(*e))
        .flat_map(|e| e.kind.points())
        .filter(|p| !held.contains(p))
        .collect();
    // a curve not taken whose two ends both go (the arc of a rounded corner between two sides moved) goes whole, its
    // centre with it: left behind, the centre held the arc back and the solve bent it
    let spanned: Vec<Id<SketchPointRec>> = sketch
        .entities
        .iter()
        .filter(|e| !entities.contains(&e.id))
        .filter(|e| {
            super::super::geometry::ends_of(&e.kind)
                .is_some_and(|ends| moved.contains(&ends.start) && moved.contains(&ends.end))
        })
        .flat_map(|e| e.kind.points())
        .filter(|p| !held.contains(p))
        .collect();
    moved.extend(spanned);
    let kept = kept_points_going(sketch, &MovedPoints { moved: &moved, held: &held });
    moved.extend(kept);
    let centres: Vec<_> = sketch
        .figures
        .iter()
        .filter_map(|f| match &f.shape {
            FigureShape::Rectangle(frame) => {
                let c = frame.corners;
                [c.first, c.second, c.third, c.fourth].iter().all(|p| moved.contains(p)).then_some(frame.centre)
            }
            FigureShape::Polygon(_) | FigureShape::Slot => None,
        })
        .collect();
    moved.extend(centres);
    moved
}

/// A tie of a point standing on no curve: the other points it names, and what it holds the point by.
struct Tie {
    others: Vec<Id<SketchPointRec>>,
    holds: Holds,
}

/// What a tie of a point standing on no curve holds it by.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Holds {
    /// It puts the point in a place of the others: on a curve, at a middle ([`super::super::cut::places_the_end`]), or
    /// on another point by a coincidence.
    Place,
    /// It measures the point from the others, or turns or lines it up with them.
    Measure,
}

/// The points a move takes and the points a tie holds where they stood, the two sets [`kept_points_going`] reads.
#[derive(Clone, Copy)]
struct MovedPoints<'a> {
    /// The points the move takes.
    moved: &'a BTreeSet<Id<SketchPointRec>>,
    /// The points held where they stood.
    held: &'a BTreeSet<Id<SketchPointRec>>,
}

/// THE POINTS STANDING ON NO CURVE THAT GO WITH WHAT MOVES: the points no curve stands on (the sharps a rounding keeps
/// of its corners), not held, every tie of which names only points that move, the moved ones or others of them, and
/// that a tie places on a moved curve or point, or that a tie of any kind binds to another such point (the width of a
/// rounded rectangle measured between two sharps). A point only measured from points of curves (a reference point
/// measured from a corner) stays, as a curve's tie to it is let go of. Left behind, the sharps' holds on the sides
/// moved were let go of and they stayed: a rounded rectangle moved by its sides left its four sharps where they were. A
/// point made for a dimension ([`qymcad_doc::SketchRec::dimension_anchors`]) goes by its place alone: its dimension is
/// its own measure, not a tie to what stays, and the solve after the move keeps it.
fn kept_points_going(sketch: &qymcad_doc::SketchRec, points: &MovedPoints<'_>) -> BTreeSet<Id<SketchPointRec>> {
    let MovedPoints { moved, held } = *points;
    let standing: BTreeSet<Id<SketchPointRec>> = sketch.entities.iter().flat_map(|e| e.kind.points()).collect();
    let lone: BTreeSet<Id<SketchPointRec>> = sketch
        .points
        .iter()
        .map(|p| p.id)
        .filter(|p| !standing.contains(p) && !held.contains(p) && !moved.contains(p))
        .collect();
    let anchors = sketch.dimension_anchors().points;
    let mut ties: BTreeMap<Id<SketchPointRec>, Vec<Tie>> = BTreeMap::new();
    for c in sketch.constraints.iter() {
        let mut named = Vec::new();
        c.kind.each_point(&mut |q| named.push(q));
        let measures_an_anchor = |p: &Id<SketchPointRec>| c.dimension.is_some() && anchors.contains(p);
        for p in named.iter().copied().filter(|p| lone.contains(p) && !measures_an_anchor(p)) {
            let place = super::super::cut::EndPlace { end: p, ends_a_curve: &standing };
            let others = named.iter().copied().filter(|q| *q != p).collect();
            let places = super::super::cut::places_the_end(&c.kind, place)
                || matches!(c.kind, ConstraintKind::Coincident { .. });
            let holds = if places { Holds::Place } else { Holds::Measure };
            ties.entry(p).or_default().push(Tie { others, holds });
        }
    }
    let mut going: BTreeSet<Id<SketchPointRec>> = ties.keys().copied().collect();
    // a point with a tie to what stays stays, and so may another tied to it: let go until none is
    loop {
        let before = going.len();
        let all = going.clone();
        going.retain(|p| {
            ties.get(p)
                .is_some_and(|own| own.iter().flat_map(|t| &t.others).all(|q| moved.contains(q) || all.contains(q)))
        });
        if going.len() == before {
            break;
        }
    }
    // placed on what moves, or tied to such a point
    let mut reached: BTreeSet<Id<SketchPointRec>> = BTreeSet::new();
    let mut grew = true;
    while grew {
        grew = false;
        for p in &going {
            let Some(own) = ties.get(p) else { continue };
            let by_a_hold = own.iter().any(|t| t.holds == Holds::Place && t.others.iter().any(|q| moved.contains(q)));
            let by_one_going = own.iter().flat_map(|t| &t.others).any(|q| reached.contains(q));
            if !reached.contains(p) && (by_a_hold || by_one_going) {
                reached.insert(*p);
                grew = true;
            }
        }
    }
    reached
}

/// Takes out the ties a move lets go of ([`ties_to_what_stays`]), by the one delete policy.
pub(super) fn lift(edit: &mut Edit<'_>, mut applied: Applied, lifted: &[AnyId]) -> Result<Applied, Refusal> {
    let doomed = crate::remove::deletion(edit.view().as_view(), lifted, crate::Cascade::Alone);
    crate::remove::remove_all(edit, &doomed)?;
    applied.removed.extend(doomed);
    Ok(applied)
}

/// Takes the points `going` through `map`.
pub(in crate::sketch) fn move_points(work: &mut Work<'_, '_>, going: &BTreeSet<Id<SketchPointRec>>, map: Map2) {
    for point in going.iter().copied() {
        if let Some(at) = work.at(point) {
            work.move_point(point, map.point(at));
        }
    }
}

/// Takes the tangents given at the points `going` through `how`, as a turn or a scale takes the points
/// ([`carry_tangents`]). Reported behaviour: an imported drawing turned by the tool had its nodes turned and its
/// tangents left standing, and every spline of it came out bent.
pub(super) fn take_tangents(work: &mut Work<'_, '_>, going: &BTreeSet<Id<SketchPointRec>>, how: &dyn Fn(Vec2) -> Vec2) {
    let splines: Vec<Id<EntityRec>> = work
        .sketch
        .entities
        .iter()
        .filter(
            |e| matches!(&e.kind, EntityKind::Spline { nodes, .. } if nodes.iter().any(|n| going.contains(&n.point))),
        )
        .map(|e| e.id)
        .collect();
    let mut store = StoreEdit::over(&mut work.sketch.entities);
    for spline in splines {
        if let Some(entity) = store.get_mut(spline)
            && let EntityKind::Spline { nodes, .. } = &mut entity.kind
        {
            nodes.iter_mut().filter(|node| going.contains(&node.point)).for_each(|node| carry_tangents(node, how));
        }
    }
}

/// Turns the sides of turned rectangles whose both ends were turned, and the turn a polygon holds whose every corner
/// was turned: their held turn goes with them. A turn held by a formula is let go: the polygon turned stands where it
/// was turned, held by its corners.
pub(super) fn turn_sides(work: &mut Work<'_, '_>, moved: &BTreeSet<Id<SketchPointRec>>, by: Angle) {
    turn_polygons(work, moved, by);
    let ids: Vec<_> = work.sketch.constraints.ids().collect();
    let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
    for id in ids {
        if let Some(c) = constraints.get_mut(id)
            && let ConstraintKind::Orientation { side, turn } = &mut c.kind
            && moved.contains(&side.start)
            && moved.contains(&side.end)
        {
            *turn = Angle::radians(turn.to_radians() + by.to_radians());
        }
    }
}

/// Scales the radii of the circles among the curves.
pub(super) fn scale_circles(work: &mut Work<'_, '_>, entities: &[Id<EntityRec>], factor: f64) {
    let mut store = StoreEdit::over(&mut work.sketch.entities);
    for entity in entities {
        if let Some(e) = store.get_mut(*entity)
            && let EntityKind::Circle { radius, .. } = &mut e.kind
        {
            *radius = Length::mm(radius.mm * factor);
        }
    }
}

/// The driving length dimensions whose points were all scaled, with their numbers: a scale scales them too, or the
/// solve would pull the scaled curves back to their dimensions.
pub(super) fn scaled_dimensions(work: &Work<'_, '_>, moved: &BTreeSet<Id<SketchPointRec>>) -> Vec<Scaled> {
    work.sketch
        .constraints
        .iter()
        .filter(|c| !matches!(c.kind, ConstraintKind::Angle { .. } | ConstraintKind::AngleLines { .. }))
        .filter_map(|c| {
            let Dimension { value, mode, .. } = c.dimension.as_ref()?;
            let ValueInput::Literal(number) = value.input() else {
                return None;
            };
            let mut inside = *mode == DimMode::Driving;
            c.kind.each_point(&mut |p| inside &= moved.contains(&p));
            inside.then_some(Scaled { constraint: c.id, number: *number })
        })
        .collect()
}

/// A dimension to scale and its number.
pub(super) struct Scaled {
    /// The dimension.
    pub(super) constraint: Id<ConstraintRec>,
    /// Its number before the scale.
    pub(super) number: f64,
}

/// The turn each polygon holds whose every corner was turned, turned with them by `by`.
fn turn_polygons(work: &mut Work<'_, '_>, moved: &BTreeSet<Id<SketchPointRec>>, by: Angle) {
    let turned: Vec<Id<qymcad_doc::FigureRec>> = work
        .sketch
        .figures
        .iter()
        .filter(|figure| matches!(&figure.shape, FigureShape::Polygon(polygon) if polygon.turn.is_some()))
        .filter(|figure| {
            figure.curves.iter().filter_map(|c| work.sketch.entities.get(*c)).all(|entity| {
                let EntityKind::Line(line) = entity.kind else { return true };
                moved.contains(&line.start) && moved.contains(&line.end)
            })
        })
        .map(|figure| figure.id)
        .collect();
    let mut figures = StoreEdit::over(&mut work.sketch.figures);
    for id in turned {
        if let Some(figure) = figures.get_mut(id)
            && let FigureShape::Polygon(polygon) = &mut figure.shape
        {
            polygon.turn = match polygon.turn.as_ref().map(qymcad_doc::Value::input) {
                Some(ValueInput::Literal(deg)) => Some(qymcad_doc::Value::literal(deg + by.to_degrees())),
                Some(ValueInput::Formula(_)) | None => None,
            };
        }
    }
}
