//! The extension of a curve to what it meets: where an end reaches, the sides asked, the end extended and the node
//! grown, the places shown before the click, and the trim that runs along a trail.

use super::{
    Anchors, Applied, BTreeSet, ConstraintKind, Crossing, Curve, Edit, End, EndPlace, EntityKind, EntityRec,
    ExtendCurve, ExtendEnds, ExtendTill, Id, Leftovers, MeetReach, Point2, Refusal, Segment2, SketchPointRec,
    SketchRec, StoreEdit, TrialProbe, TrimAt, TrimPath, Work, end_joined, ends_of, finish, places_the_end, relay,
    stands::keep_what_holds, tol, trim_one,
};

/// The extension of a curve from its end nearest a point to the next curve its way on meets: the end, the curve
/// stretched.
pub(in crate::sketch) struct Extension {
    /// The end moved.
    pub(in crate::sketch) end: Id<SketchPointRec>,
    /// Which end of the curve.
    pub(in crate::sketch) side: End,
    /// The curve stretched.
    pub(in crate::sketch) curve: Curve,
}

/// The end of the curve `entity` on the side `side` extended to the curve `till` names when its way on meets it, else
/// to the next curve its way on meets, as the released `curve_extension` took each end; `None` for a closed curve, or
/// when its way on meets nothing.
fn extension_at(sketch: &SketchRec, entity: Id<EntityRec>, side: End, till: ExtendTill) -> Option<Extension> {
    let met = reaches(sketch, entity, side);
    let named = match till {
        ExtendTill::Next => None,
        ExtendTill::Curve(to) => met.iter().position(|m| m.by == to),
    };
    let nearest = || {
        met.iter()
            .enumerate()
            .min_by(|a, b| a.1.reach.curve.length().total_cmp(&b.1.reach.curve.length()))
            .map(|(k, _)| k)
    };
    let pick = named.or_else(nearest)?;
    met.into_iter().nth(pick).map(|m| m.reach)
}

/// Every curve the way on of the end of `entity` on the side `side` meets, the end stretched to each.
fn reaches(sketch: &SketchRec, entity: Id<EntityRec>, side: End) -> Vec<Met> {
    let Some(record) = sketch.entities.get(entity) else { return Vec::new() };
    let (Some(curve), Some(ends)) = (sketch.curve(record), ends_of(&record.kind)) else { return Vec::new() };
    let end = match side {
        End::Start => ends.start,
        End::Finish => ends.end,
    };
    sketch
        .entities
        .iter()
        .filter(|e| e.id != entity)
        .filter_map(|e| {
            let other = sketch.curve(e)?;
            let stretched = curve.stretched(side, &other)?;
            Some(Met { by: e.id, reach: Extension { end, side, curve: stretched } })
        })
        .collect()
}

/// A curve the way on of an end meets, and the end stretched to it.
struct Met {
    by: Id<EntityRec>,
    reach: Extension,
}

/// The ends of the curve `op.entity` the request moves: the one nearer its point, or both.
fn sides_asked(sketch: &SketchRec, op: ExtendCurve) -> Vec<End> {
    match op.ends {
        ExtendEnds::Both => vec![End::Start, End::Finish],
        ExtendEnds::Nearer => {
            // the end whose way on meets the curve pointed at goes first, as the released Extend took it
            if let ExtendTill::Curve(to) = op.till
                && let Some(side) = [End::Finish, End::Start]
                    .into_iter()
                    .find(|side| reaches(sketch, op.entity, *side).iter().any(|m| m.by == to))
            {
                return vec![side];
            }
            let at = sketch.entities.get(op.entity).and_then(|e| sketch.curve(e)).and_then(|c| c.ends());
            match at {
                Some(at) if op.near.distance(at.start) <= op.near.distance(at.end) => vec![End::Start],
                Some(_) => vec![End::Finish],
                None => Vec::new(),
            }
        }
    }
}

/// How the curve `op.entity` extends: an extension of each end asked whose way on meets a curve and which is not
/// shared with another curve, but for a spline, which grows a node past an end joined ([`grows_a_node`]). Asked for
/// both ends, an end that meets nothing or is joined stays as long as the other one goes.
///
/// # Errors
///
/// No end asked goes: the refusal that an end is joined, when one is, else that the way on meets nothing.
pub(in crate::sketch) fn extensions(sketch: &SketchRec, op: ExtendCurve) -> Result<Vec<Extension>, Refusal> {
    let mut found = Vec::new();
    let mut joined = None;
    for side in sides_asked(sketch, op) {
        let Some(reach) = extension_at(sketch, op.entity, side, op.till) else { continue };
        if end_joined(sketch, op.entity, reach.end) && !grows_a_node(sketch, op.entity) {
            joined = joined.or(Some(reach.end));
        } else {
            found.push(reach);
        }
    }
    if !found.is_empty() {
        return Ok(found);
    }
    Err(joined.map_or_else(super::super::refusals::no_meeting, super::super::refusals::end_joined))
}

/// Extends a curve to the next curve it meets, at one end or at both, one end after the other. Each end moved lets go
/// of what held its place and is tied to nothing new, as the released `extend_curve_by` moved it.
pub(in crate::sketch) fn extend(edit: &mut Edit<'_>, op: ExtendCurve) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let sides: Vec<End> = extensions(&work.sketch, op)?.into_iter().map(|reach| reach.side).collect();
    for side in sides {
        let Some(reach) = extension_at(&work.sketch, op.entity, side, op.till) else { continue };
        extend_end(&mut work, op.entity, &reach)?;
    }
    let applied = work.close()?;
    finish(edit, applied, &Leftovers { sketch: op.sketch, gone: &[], keep: &[] })
}

/// Whether the curve `entity` extends by a node of its own past an end joined to another curve: a spline does, the end
/// it had staying a node within, so it stays joined; every other curve is refused there. A free end of any curve,
/// a spline's too, moves to where it lands.
fn grows_a_node(sketch: &SketchRec, entity: Id<EntityRec>) -> bool {
    sketch.entities.get(entity).is_some_and(|e| matches!(e.kind, EntityKind::Spline { .. }))
}

/// Lays the curve `entity` again stretched as `reach` says, its moved end let go of what held its place. A spline
/// whose end is joined to another curve grows a new end past it, the joined end staying where it is.
fn extend_end(work: &mut Work<'_, '_>, entity: Id<EntityRec>, reach: &Extension) -> Result<(), Refusal> {
    let ends = work
        .sketch
        .entities
        .get(entity)
        .and_then(|e| ends_of(&e.kind))
        .ok_or_else(super::super::refusals::no_meeting)?;
    let stretched = reach.curve.clone();
    if grows_a_node(&work.sketch, entity) && end_joined(&work.sketch, entity, reach.end) {
        let anchors = match reach.side {
            End::Start => Anchors { start: None, end: Some(ends.end) },
            End::Finish => Anchors { start: Some(ends.start), end: None },
        };
        return relay(work, entity, &stretched, anchors);
    }
    relay(work, entity, &stretched, Anchors { start: Some(ends.start), end: Some(ends.end) })?;
    lift_place(work, reach.end);
    if let Some(at) = landing(reach) {
        work.move_point(reach.end, at);
    }
    Ok(())
}

/// Lets the point `end` go of the ties that hold its place, as the released `lift_the_place_of` did before an end was
/// moved: a coincidence with a point that ends no curve (the point of its own a figure drawn on the origin is held to
/// the origin by), and the point held on a line, a circle, an ellipse or a curve, or at a middle. A coincidence with
/// the end of another curve is a corner and stays. Reported behaviour: a line drawn from the origin, extended at its
/// start with both sides on, stayed at the origin and pulled the line it was to reach onto it.
fn lift_place(work: &mut Work<'_, '_>, end: Id<SketchPointRec>) {
    let ends_a_curve: BTreeSet<Id<SketchPointRec>> =
        work.sketch.entities.iter().flat_map(|e| e.kind.points()).collect();
    let place = EndPlace { end, ends_a_curve: &ends_a_curve };
    let holds = |kind: &ConstraintKind| places_the_end(kind, place);
    let gone: Vec<_> =
        work.sketch.constraints.iter().filter(|c| c.dimension.is_none() && holds(&c.kind)).map(|c| c.id).collect();
    let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
    for id in gone {
        let _lifted = constraints.remove(id);
    }
}

/// Where the end an extension moves lands: the end of the stretched curve on the side it was stretched at. The
/// stretched curve runs the way the curve it stretches runs, whichever end was pulled (`Curve::stretched`).
pub(in crate::sketch) fn landing(reach: &Extension) -> Option<Point2> {
    let ends = reach.curve.ends()?;
    Some(match reach.side {
        End::Start => ends.start,
        End::Finish => ends.end,
    })
}

/// The places of the sheet an extension of `op` moves: each end it pulls where it stands now, and where each end that
/// goes lands, as [`extend`] lays them. An end asked for that meets nothing, or is joined to another curve, is still
/// marked as the end the click pulls; it lands nowhere.
pub(in crate::sketch) fn extend_places(sketch: &SketchRec, op: ExtendCurve) -> ExtendPlaces {
    let mut places = ExtendPlaces { pulled: Vec::new(), lands: Vec::new() };
    let Some(ends) = sketch.entities.get(op.entity).and_then(|e| sketch.curve(e)).and_then(|c| c.ends()) else {
        return places;
    };
    for side in sides_asked(sketch, op) {
        places.pulled.push(match side {
            End::Start => ends.start,
            End::Finish => ends.end,
        });
    }
    if let Ok(reaches) = extensions(sketch, op) {
        places.lands.extend(reaches.iter().filter_map(landing));
    }
    places
}

/// The places an extension moves ([`extend_places`]).
pub(in crate::sketch) struct ExtendPlaces {
    /// The ends pulled, where they stand now.
    pub(in crate::sketch) pulled: Vec<Point2>,
    /// Where the ends that go land.
    pub(in crate::sketch) lands: Vec<Point2>,
}

/// Trims every curve a dragged path crosses, at the crossing, one after another along the path.
pub(in crate::sketch) fn power_trim(
    edit: &mut Edit<'_>,
    op: &TrimPath,
    probe: &dyn TrialProbe,
) -> Result<Applied, Refusal> {
    let mut account = Applied::in_place();
    let limit = edit.view().sketch(op.sketch).map_or(0, |s| s.entities.len()).saturating_mul(4).max(1);
    let mut done = 0;
    for pair in op.path.windows(2) {
        let segment = Curve::Line(Segment2 { from: pair[0], to: pair[1] });
        while done < limit {
            let Some(hit) = edit.view().sketch(op.sketch).and_then(|s| first_hit(s, &segment)) else {
                break;
            };
            let applied = trim_one(edit, TrimAt { sketch: op.sketch, entity: hit.by, near: hit.at })?;
            account.absorb(applied);
            done += 1;
        }
    }
    keep_what_holds(edit, op.sketch, &mut account, probe)?;
    Ok(account)
}

/// Whether a trail of the sheet crosses a curve of `sketch` anywhere along it: what a fence needs to cut anything, and
/// what the check of a [`TrimPath`] asks.
#[must_use]
pub fn trail_crosses(sketch: &SketchRec, path: &[Point2]) -> bool {
    path.windows(2).any(|pair| first_hit(sketch, &Curve::Line(Segment2 { from: pair[0], to: pair[1] })).is_some())
}

/// How many curves of `sketch` the step of a trail crosses, from its `from` to its `to`: the pieces a fence cuts at
/// that step of its drag, each curve once, as the released fence counted the spans it newly crossed in a frame
/// (`power_trim_sweep`: `done.len()`), told as "Segments trimmed: n".
#[must_use]
pub fn step_cuts(sketch: &SketchRec, step: Segment2) -> usize {
    let from = step.from;
    let segment = Curve::Line(step);
    sketch
        .entities
        .iter()
        // a curve met where the step begins was met by the step before: one piece is counted once
        .filter(|e| {
            sketch.curve(e).is_some_and(|curve| {
                segment.meet(&curve, MeetReach::Stitch).iter().any(|m| m.at.distance(from) > tol::WELD.mm)
            })
        })
        .count()
}

/// The first curve a segment crosses, by the place along the segment.
pub(in crate::sketch) fn first_hit(sketch: &SketchRec, segment: &Curve) -> Option<Crossing> {
    sketch
        .entities
        .iter()
        .filter_map(|e| sketch.curve(e).map(|c| (e.id, c)))
        .flat_map(|(by, curve)| {
            segment.meet(&curve, MeetReach::Stitch).into_iter().map(move |m| Crossing { t: m.on_first, at: m.at, by })
        })
        .min_by(|a, b| a.t.total_cmp(&b.t))
}
