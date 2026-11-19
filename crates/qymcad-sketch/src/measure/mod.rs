//! The tools of a sketch that measure and hold: the dimension (with the arc length and the edge distance as its
//! modes, each with a command row of its own, and a body edge measured through its projection), the radius or
//! diameter dimension, the angle dimension by two lines or three points, the twelve constraints (picked first then the
//! button, or the button first then the picks, several in one step), the projection of body edges or a face outline,
//! and the measure on the sheet; and the drag of the label of a dimension, taken by a drag of it with nothing in hand.
//!
//! The one job owned here: the tools that tie geometry by values and relations or read it, each a spec plus hooks
//! that build a [`qymcad_ops::SketchOp`] request, the measure building none.

mod angle;
mod constrain;
mod dim;
mod edge;
mod gap;
mod geometry;
mod label;
mod made;
mod middles;
mod picked;
mod project;
mod radius;
mod ruler;
mod shared;
mod sign;
mod steps;
mod ties;
mod value;

use std::sync::Arc;

use qymcad_tool::{BodyGrab, Tool, ToolContract};

pub(crate) use edge::gap_at_once;
pub(crate) use sign::switch_step;

use crate::ToolGroup;
use qymcad_tool::kit::KitFault;

/// A tool built with its contract.
pub(super) struct Built {
    tool: Arc<dyn Tool>,
    contract: ToolContract,
}

impl Built {
    /// A tool and its contract.
    fn of(tool: impl Tool + 'static, contract: ToolContract) -> Built {
        Built { tool: Arc::new(tool), contract }
    }
}

/// The presses of the view with nothing in hand that take a tool of the group: the drag of a dimension takes the drag
/// of its label.
///
/// # Errors
///
/// The first name of a grab that is no code: a literal of this crate, so the fault is the program's.
pub(crate) fn grabs() -> Result<Vec<BodyGrab>, KitFault> {
    Ok(vec![label::grab()?])
}

/// The measuring and constraining tools and their contracts.
///
/// # Errors
///
/// The first name of the group that is no code or article: every name is a literal of this crate, so the fault is
/// the program's, said when the workbench is listed.
pub(crate) fn tools() -> Result<ToolGroup, KitFault> {
    let built: [fn() -> Result<Built, KitFault>; 7] = [
        dim::dim,
        radius::dim_radius,
        angle::dim_angle,
        constrain::constrain,
        project::project,
        ruler::measure,
        label::drag,
    ];
    let mut group = ToolGroup::default();
    for make in built {
        let made = make()?;
        group.tools.push(made.tool);
        group.contracts.push(made.contract);
    }
    Ok(group)
}
