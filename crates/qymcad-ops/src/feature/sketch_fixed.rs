//! A SKETCH AN OPERATION READS FROM BELOW WHERE THE OPERATION IS PUT IN: a sketch does not depend on the history, so an
//! operation put in at the rollback bar may build from a sketch drawn after it, on a face an operation below the bar
//! makes. Such a sketch is fixed on a datum plane of its own laid where it stands now - its X held as it stands, its
//! origin where it is ([`crate::assembly::seat_on_datum`]) - the plane's node put in where the operation goes and the
//! operation right after it; the timeline then moves the sketch up to the operation
//! ([`qymcad_doc::TimelineEdit::insert`]). The one job owned here: the sketches an operation fixes, for the check and
//! for the write alike.

use qymcad_doc::{
    AnyId, ComponentRec, DocView, Edit, FeatureKind, Id, Node, NodeDraft, NodePlace, Refusal, SketchRec, check_insert,
    node_holding, read_last,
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

/// THE SKETCHES `spec`, PUT IN AT `place` IN `part`, READS THAT READ FROM BELOW THE PLACE, FIXED WHERE THEY STAND: each
/// read sketch whose lowest read - the face or the datum plane it stands on, a body it projects, by id or by name - the
/// timeline finds below the place ([`read_last`]). A sketch that cannot be fixed - never laid, or still reading from
/// below once fixed (a body it projects) - answers the refusal of the insert; with none to fix, the insert as it is
/// ([`check_insert`]).
///
/// # Errors
///
/// The refusal of the insert, as it is or with the sketches fixed.
pub(super) fn to_fix(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    spec: &FeatureKind,
    part: Id<ComponentRec>,
    place: NodePlace,
) -> Result<Vec<ToFix>, Refusal> {
    // the operation put in as it is, on a copy, by the timeline's own insert; a sketch it reads that reads, by id or by
    // name, what stands below the place is fixed where it stands even when the insert passes - a datum reading a face
    // by name the order alone does not see
    let trial = check_insert(&view, NodeDraft { kind: spec, part, place, loose: &[] }).err();
    let above: Vec<Id<Node>> =
        super::nodes_above(view, part, super::Above::Place(place)).iter().map(|n| n.id).collect();
    let named = super::named_reads(view, facts);
    let sketches = qymcad_doc::sketches_read(view, spec, qymcad_doc::SketchReads::Any);
    let as_it_is = || trial.clone().map_or(Ok(Vec::new()), Err);
    let mut fixed = Vec::new();
    for sketch in sketches {
        let Some(holder) = node_holding(view, AnyId::Sketch(sketch)) else { continue };
        // the timeline says what the sketch reads lowest, through the plane it stands on too ([`read_last`])
        let below = read_last(view, AnyId::Sketch(sketch), &named).is_some_and(|last| !above.contains(&last));
        if !below {
            continue;
        }
        let Ok(world) = seen_world(view, facts, AnyId::Component(holder.part)) else { return as_it_is() };
        let Some(frame) = stands_in_part(facts, sketch, world) else { return as_it_is() };
        fixed.push(ToFix { sketch, part: holder.part, frame });
    }
    // no sketch to fix: the insert as it is
    if fixed.is_empty() {
        return as_it_is();
    }
    // the insert tried again with the sketches fixed, which then read nothing below by their seat: what else they read
    // from below (a body they project) and what the operation reads besides (a body past the bar) the run refuses alike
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
        let held = [HeldOn { sketch: one.sketch, frame: one.frame }];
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

/// ONE SKETCH FIXED ON A DATUM PLANE OF ITS OWN WHERE IT STANDS NOW ([`fix`]): the plane where its support last held
/// it, its X and its origin kept - the answer to a sketch whose support is gone that keeps it where it is. The plane
/// reads nothing, so its node stands first in the part: the rollback bar never hides it and nothing is moved for it.
/// What was made and taken away.
///
/// # Errors
///
/// The sketch gone or never laid; the refusal of a write.
pub(crate) fn fixed_where_it_stands(
    edit: &mut Edit<'_>,
    facts: &dyn DerivedFacts,
    sketch: Id<SketchRec>,
) -> Result<crate::Applied, Refusal> {
    let view = edit.view().as_view();
    let gone = || Refusal::gone(AnyId::Sketch(sketch));
    let holder = node_holding(view, AnyId::Sketch(sketch)).ok_or_else(gone)?;
    let part = holder.part;
    let world = seen_world(view, facts, AnyId::Component(part))?;
    let frame = stands_in_part(facts, sketch, world).ok_or_else(gone)?;
    let fixed = fix(edit, &[ToFix { sketch, part, frame }], NodePlace::AtStart)?;
    Ok(crate::Applied { made: fixed.made, removed: fixed.removed })
}
