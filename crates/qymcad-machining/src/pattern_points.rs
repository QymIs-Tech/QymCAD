//! THE COPIES AT THE POINTS OF A SKETCH: the points and the circles picked with "Pattern" read into the shifts of the
//! copies from the first of them, in the axes of the setup of the operations, and the operations told whose points
//! moved in the CAD since. The one job owned here: the slot of the points and that one reading, for the copies asked
//! and for the watch alike.

use qymcad_cam::{OpCopies, OperationEntry, OperationId, PartEntry, PointCopies, SetupId, SketchPick};
use qymcad_doc::{AnyId, Refusal};
use qymcad_math::{Placement, Vec2};
use qymcad_ops::{RunsRefused, SketchRead, SketchSpots, sketch_spots};
use qymcad_phrase::{Key, key};
use qymcad_pick::{PickScope, SketchKind, WantKind, Wants};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{ChoiceKey, Condition, ModeIs, ModeKey, SectionRequest, Shown, SlotKey, SlotSpec, TakesBefore};

use crate::chain::ChainRead;
use crate::drills::holes_slot;
use crate::named::picks_in;
use crate::path_view::setup_measured;
use crate::patterns::{CopiesSaid, KIND, POINTS};
use crate::section::told;
use crate::taken::{Freshness, PartWanted, PlaneInPart, SketchLaid, part_drawn_in, plane_in_part, record, unplaced};

/// The slot of the points.
pub(crate) const AT: &str = "at";

/// THE SLOT OF THE POINTS, shown while the copies stand at points and an operation is picked in `rows`: points and
/// circles of a sketch, or the row of a sketch for every one of it.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn points_slot(rows: &SlotKey) -> Result<SlotSpec, KitFault> {
    let at_points = ModeIs { group: ModeKey::new(KIND)?, choice: ChoiceKey::new(POINTS)? };
    Ok(SlotSpec {
        wants: Wants {
            kinds: vec![WantKind::Sketch(SketchKind::Point), WantKind::Sketch(SketchKind::Curve)],
            scope: PickScope::AnyVisible,
        },
        before: TakesBefore::Never,
        shown: Shown::When(Condition::All(vec![Condition::Filled(rows.clone()), Condition::Mode(at_points)])),
        ..holes_slot(&SlotKey::new(AT)?, key!("cam-copies-points-ask"))
    })
}

/// THE COPIES `request` ASKS OF `rows` AT THE POINTS IT PICKS, in the axes of the setup the operations lie in.
///
/// # Errors
///
/// Operations of two setups, whose axes differ; the refusals of [`points_laid`].
pub(crate) fn points_asked(
    request: &SectionRequest,
    rows: &[OperationId],
    read: ChainRead<'_>,
) -> Result<OpCopies, Refusal> {
    let mut setups = rows.iter().filter_map(|id| read.section.operation(*id)).map(|op| op.setup);
    let setup = setups.next().ok_or_else(|| told(&CopiesSaid::NoOperation))?;
    if setups.any(|other| other != setup) {
        return Err(told(&CopiesSaid::TwoSetups));
    }
    let picks: Vec<AnyId> = picks_in(request, AT).iter().filter_map(record).collect();
    let axes = setup_measured(setup, read.section).map_err(|refusal| told(&refusal))?.frame;
    points_laid(PointsAsk { picks: &picks, setup, axes }, read).map(OpCopies::AtPoints)
}

/// Points picked and the setup their copies are cut in.
#[derive(Clone, Copy)]
struct PointsAsk<'a> {
    /// The records picked, all of one sketch.
    picks: &'a [AnyId],
    setup: SetupId,
    /// The axes of the setup in the world.
    axes: Placement,
}

/// THE COPIES THE PICKS OF ONE SKETCH MAKE ([`sketch_spots`]): from the first place to every one, along the axes of the
/// sketch as its part lies in the machining - a sketch of a part brought in turns with its copy - and then along those
/// of the setup. The steps between the points are carried, not the points: where the sketch, the part and the zero
/// stand changes no digit of them.
///
/// # Errors
///
/// The refusal of the reading of the sketch.
fn points_laid(ask: PointsAsk<'_>, read: ChainRead<'_>) -> Result<PointCopies, Refusal> {
    let sketch = SketchRead { doc: read.doc, facts: read.facts, evaluation: read.evaluation };
    let SketchSpots { sketch: id, plane, spots } = sketch_spots(sketch, ask.picks).map_err(|refused| told(&refused))?;
    let first = spots.first().ok_or_else(|| told(&RunsRefused::NotASpot))?.at;
    let laid = SketchLaid { sketch: id, world: plane };
    // a sketch of no part brought in - a layout of the whole table - stands as the CAD has it
    let plane = plane_in_part(read.doc, read.facts, laid).ok().map_or(
        plane,
        |PlaneInPart { drawn, plane: in_part, .. }| {
            let wanted = PartWanted { kept: &[], setup: Some(ask.setup) };
            let on = part_drawn_in(read.section, drawn, wanted);
            on.map_or(plane, |PartEntry { part, .. }| in_part.moved(part.placed))
        },
    );
    let to_setup = ask.axes.inverse();
    let shifts = spots.iter().map(|spot| {
        let step = spot.at - first;
        let along = to_setup.direction(plane.x.get() * step.x + plane.y.get() * step.y);
        Vec2 { x: along.x, y: along.y }
    });
    let picks = ask.picks.iter().filter_map(|id| SketchPick::of(*id)).collect();
    Ok(PointCopies { sketch: id, picks, shifts: shifts.collect() })
}

/// HOW THE POINTS THE COPIES OF `entry` STAND AT ARE NOW: read again and standing alike, or otherwise, or no longer
/// read; the same while the sketch is unplaced or the setup not measured, which tell nothing of the points.
fn fresh(entry: OperationEntry<'_>, read: ChainRead<'_>) -> Freshness {
    let points = match &entry.op.copies {
        OpCopies::AtPoints(points) => points,
        OpCopies::One | OpCopies::Laid(_) => return Freshness::Same,
    };
    let setup = entry.op.setup;
    let Ok(laid) = setup_measured(setup, read.section) else { return Freshness::Same };
    let axes = laid.frame;
    if unplaced(read, points.sketch) {
        return Freshness::Same;
    }
    let picks: Vec<AnyId> = points.picks.iter().map(|pick| pick.id()).collect();
    match points_laid(PointsAsk { picks: &picks, setup, axes }, read) {
        Ok(now) if now.stand_as(points) => Freshness::Same,
        Ok(_) => Freshness::Changed,
        Err(_) => Freshness::Gone,
    }
}

/// WHAT THE ROW OF `entry` SAYS OF THE POINTS ITS COPIES STAND AT; `None` while they stand where they stood.
pub(crate) fn said(entry: OperationEntry<'_>, read: ChainRead<'_>) -> Option<Key> {
    match fresh(entry, read) {
        Freshness::Same => None,
        Freshness::Changed => Some(key!("cam-copies-changed")),
        Freshness::Gone => Some(key!("cam-copies-gone")),
    }
}
