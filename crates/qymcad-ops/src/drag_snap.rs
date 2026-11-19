//! The snap of an amount dragged by the hand: a travel to the step of the grid, a turn to the step of a ring, counted
//! from where the drag began. The one job owned here, so a handle of a tool and the drag of a part a joint places snap
//! by one rule.
//!
//! The amount is snapped, not the value it moves: a drive that stood at 7.3 mm moves to 8.3, 9.3 on a grid of 1 mm,
//! as the old gizmo of a joint added the snapped amount to where the drag started. A value snapped to the grid itself
//! would jump on the first move by up to half a step the pointer never asked for.

use qymcad_doc::RelationMotion;
use qymcad_math::{Angle, Length};

/// The steps a drag snaps to: the person's snapping choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragSteps {
    /// The step of a travel.
    pub grid: Length,
    /// The step of a turn.
    pub turn: Angle,
}

/// Whether a drag snaps, by the switch of the path bar of the workbench worked in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragSnap {
    /// The amount follows the pointer as it is.
    Free,
    /// The amount snaps to these steps.
    Stepped(DragSteps),
}

impl DragSnap {
    /// The amount `by` dragged so far, mm for a travel and deg for a turn, as the drag lays it: the nearest whole
    /// number of steps when the drag snaps, as it is otherwise or where the step is not a positive number.
    #[must_use]
    pub fn amount(self, by: f64, motion: RelationMotion) -> f64 {
        let DragSnap::Stepped(steps) = self else { return by };
        let step = match motion {
            RelationMotion::Travel => steps.grid.mm,
            RelationMotion::Turn => steps.turn.to_degrees(),
        };
        if step.is_finite() && step > 0.0 { (by / step).round() * step } else { by }
    }
}
