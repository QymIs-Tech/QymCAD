//! WHAT THE SHEET OF THE OPEN SKETCH SNAPS TO AND HANDS A TOOL: the snap of the sheet for the tool in hand (where the
//! curve it draws starts, whether it ties, the points it moves, the person's snapping choices) and what a box drawn
//! with a tool waiting for things gives it. The one job owned here: the snap and the box as the view's frame reads
//! them for the tool in hand.

use qymcad_doc::Id;
use qymcad_math::Length;
use qymcad_pick::{Hit, Inference, SnapSettings, Ties};
use qymcad_settings::SnapInference;
use qymcad_viewport::SheetSnap;

use crate::program::Program;

/// What a box hands a tool waiting for things: what it took, the points that are ends of the curves it took left out
/// (a window round lines means the lines).
pub(crate) fn boxed_for_tool(hits: &[Hit], world: &crate::program::World) -> Vec<Hit> {
    let read = world.session.read();
    let ends: Vec<Id<qymcad_doc::SketchPointRec>> = hits
        .iter()
        .filter_map(|hit| match *hit {
            Hit::Sketch { sketch, hit: qymcad_pick::SketchHit::Curve { curve, .. } } => {
                read.doc().sketch(sketch).and_then(|held| held.entities.get(curve)).map(|entity| entity.kind.points())
            }
            Hit::Face { .. }
            | Hit::Edge { .. }
            | Hit::Corner { .. }
            | Hit::Body { .. }
            | Hit::Plane { .. }
            | Hit::Axis { .. }
            | Hit::Sketch { .. }
            | Hit::Contour { .. }
            | Hit::DatumPoint { .. }
            | Hit::Place { .. }
            | Hit::Handle { .. }
            | Hit::Row { .. }
            | Hit::Glyph { .. } => None,
        })
        .flatten()
        .collect();
    hits.iter()
        .copied()
        .filter(
            |hit| !matches!(hit, Hit::Sketch { hit: qymcad_pick::SketchHit::Point(point), .. } if ends.contains(point)),
        )
        .collect()
}

/// The snap of the sheet for the tool in hand: where the curve it draws starts, whether it ties, the points it moves.
pub(crate) fn sheet_snap<'a>(program: &Program, moving: &'a [Id<qymcad_doc::SketchPointRec>]) -> SheetSnap<'a> {
    let held = program.hand.tools.held();
    let drawing_from = held.as_ref().and_then(|tool| tool.derived.drawing_from);
    let closes_at = held.as_ref().and_then(|tool| tool.derived.closes_at);
    let ties = held.as_ref().map(|tool| tool.derived.ties).unwrap_or_default();
    SheetSnap { settings: snap_settings(&program.world, ties), drawing_from, closes_at, moving }
}

/// What the cursor snaps to on a sheet, as the settings and the tool in hand say: nothing with "no ties" lit on the
/// bar of a drawing tool.
fn snap_settings(world: &crate::program::World, ties: Ties) -> SnapSettings {
    let snapping = &world.store.settings().snap;
    SnapSettings {
        ties,
        inference: match snapping.inference {
            SnapInference::On => Inference::On,
            SnapInference::Off => Inference::Off,
        },
        grid: Length::mm(snapping.grid.0),
    }
}
