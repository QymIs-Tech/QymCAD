//! A SKETCH AN OPERATION READS FROM BELOW WHERE THE OPERATION IS PUT IN: a sketch does not depend on the history, so an
//! operation put in at the rollback bar may build from a sketch drawn after it, on a face an operation below the bar
//! makes. Such a sketch is fixed on a datum plane of its own laid where it stands now - its X held as it stands, its
//! origin where it is ([`crate::assembly::seat_on_datum`]) - the plane's node put in where the operation goes and the
//! operation right after it; the timeline then moves the sketch up to the operation
//! ([`qymcad_doc::TimelineEdit::insert`]). The one job owned here: the sketches an operation fixes, for the check and
//! for the write alike.

use qymcad_doc::{
    AnyId, ComponentRec, DocView, Edit, FeatureKind, Id, Node, NodeDraft, NodePlace, ProjectionSource, Refusal,
    SketchRec, check_insert, check_reorder, node_holding,
};
use qymcad_math::Frame3;

use crate::assembly::{DatumSeat, HeldOn, seat_on_datum, stands_in_part};
use crate::sketch::{drop_refs, left_unread};
use crate::{DerivedFacts, seen_world};

/// A sketch an operation put in at a place reads that cannot come up to it as it lies, and where it stands in its part.
#[derive(Clone, Copy, Debug)]
pub(super) struct ToFix {
    /// The sketch.
    pub(super) sketch: Id<SketchRec>,
    /// Its part.
    pub(super) part: Id<ComponentRec>,
    /// Where it stands in its part now.
    pub(super) frame: Frame3,
}

/// THE SKETCHES `spec`, PUT IN AT `place` IN `part`, READS FROM BELOW THAT ARE FIXED WHERE THEY STAND: none when the
/// timeline puts the operation in as it is ([`check_insert`]); else each read sketch whose node stands below the place
/// and that the timeline cannot move up to it as it lies (it lies on a face or a datum plane made below the place). A
/// sketch that cannot be fixed - never laid, or projecting a body made below the place, which it would still read -
/// answers the refusal of the move ([`check_reorder`]); with none to fix, the refusal of the insert.
///
/// # Errors
///
/// The refusal of the move of a sketch that cannot be fixed; the refusal of the insert when no sketch is to be fixed.
pub(super) fn to_fix(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    spec: &FeatureKind,
    part: Id<ComponentRec>,
    place: NodePlace,
) -> Result<Vec<ToFix>, Refusal> {
    // the operation put in as it is, on a copy, by the timeline's own insert: every sketch it reads directly comes up
    // to it, or none needs fixing - the check and the write answer alike
    let Err(trial) = check_insert(&view, NodeDraft { kind: spec, part, place, loose: &[] }) else {
        return Ok(Vec::new());
    };
    let above: Vec<Id<Node>> =
        super::nodes_above(view, part, super::Above::Place(place)).iter().map(|n| n.id).collect();
    let mut sketches: Vec<Id<SketchRec>> = Vec::new();
    for id in spec.refs().ids() {
        let sketch = if let AnyId::Sketch(sketch) = id { Some(sketch) } else { view.sketch_of(id) };
        if let Some(sketch) = sketch
            && !sketches.contains(&sketch)
        {
            sketches.push(sketch);
        }
    }
    let mut fixed = Vec::new();
    for sketch in sketches {
        let Some(holder) = node_holding(view, AnyId::Sketch(sketch)) else { continue };
        if above.contains(&holder.id) {
            continue;
        }
        let Err(refusal) = check_reorder(&view, holder.id, place) else { continue };
        let projects_below = view.sketch(sketch).is_some_and(|rec| {
            rec.projections.iter().any(|projection| {
                let body = match &projection.source {
                    ProjectionSource::Edge { body, .. } | ProjectionSource::Face { body, .. } => body,
                };
                !above.contains(&body.node)
            })
        });
        if projects_below {
            return Err(refusal);
        }
        let Ok(world) = seen_world(view, facts, AnyId::Component(holder.part)) else { return Err(refusal) };
        let Some(frame) = stands_in_part(facts, sketch, world) else { return Err(refusal) };
        fixed.push(ToFix { sketch, part: holder.part, frame });
    }
    // the insert refused and no sketch can be fixed: the run would answer the insert's refusal
    if fixed.is_empty() {
        return Err(trial);
    }
    // the insert tried again with the sketches fixed, which then read nothing below: what else it reads from below
    // (a body past the bar) the run refuses alike
    let loose: Vec<Id<SketchRec>> = fixed.iter().map(|one| one.sketch).collect();
    check_insert(&view, NodeDraft { kind: spec, part, place, loose: &loose })?;
    Ok(fixed)
}

/// Fixes each sketch of `sketches` on a datum plane of its own laid where it stands, each plane's node put in at
/// `place`, the external references the sketches leave unread taken away. Where the operation goes after them: right
/// after the last plane's node, or `place` when nothing was fixed; and what was made.
///
/// # Errors
///
/// The refusal of a write: a sketch gone, an id taken.
pub(super) fn fix(edit: &mut Edit<'_>, sketches: &[ToFix], place: NodePlace) -> Result<Fixed, Refusal> {
    let mut fixed = Fixed { place, made: Vec::new(), removed: Vec::new() };
    for one in sketches {
        let stale = left_unread(edit, one.sketch);
        let held = [HeldOn { sketch: one.sketch, x: one.frame.x }];
        let seat = DatumSeat {
            origin: one.frame.origin,
            normal: one.frame.normal(),
            part: one.part,
            place: fixed.place,
            sketches: &[one.sketch],
            held: &held,
        };
        let made = seat_on_datum(edit, &seat)?;
        if let Some(AnyId::Node(node)) = made.iter().copied().find(|id| matches!(id, AnyId::Node(_))) {
            fixed.place = NodePlace::After(node);
        }
        fixed.made.extend(made);
        drop_refs(edit, &stale)?;
        fixed.removed.extend(stale);
    }
    Ok(fixed)
}

/// What fixing the sketches an operation reads did.
pub(super) struct Fixed {
    /// Where the operation goes.
    pub(super) place: NodePlace,
    /// The planes and nodes made.
    pub(super) made: Vec<AnyId>,
    /// The external references taken away.
    pub(super) removed: Vec<AnyId>,
}
