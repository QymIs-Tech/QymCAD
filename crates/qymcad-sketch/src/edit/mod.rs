//! The editing tools of a sketch: trim (a click, or a fence across curves), extend, break, corner fillet and corner
//! chamfer (a corner at a time, or every corner of a shape), offset, mirror, delete, move, copy, rotate, scale, the
//! linear and the circular pattern, the copy and the cut of geometry to the clipboard by a base point, and insert of
//! the geometry the clipboard holds.
//!
//! The one job owned here: the tools that change curves already drawn, each a spec plus hooks that build a
//! [`qymcad_ops::SketchOp`] request (insert: the clipboard's paste request), with its contract.
//!
//! - `kit`: the frame every editing tool is held in and what they share (slots of curves and places, the values a
//!   click gives them, the base of a spec and of a contract).
//! - `cut`: trim, extend, break. `corner`: the corner fillet and chamfer, with every corner of a shape at once;
//!   `corner_zone`: the corner a click or the hover of one names near a corner. `offset`, `mirror`, `delete`.
//!   `transform`: move, copy, rotate, scale. `pattern`: the linear and the circular pattern. `paste`: insert. `clip`:
//!   copy and cut to the clipboard.

mod clip;
mod corner;
mod corner_zone;
mod cut;
mod delete;
mod kit;
mod mirror;
mod offset;
mod paste;
mod pattern;
mod transform;

use crate::ToolGroup;
use qymcad_tool::kit::KitFault;

/// The editing tools and their contracts.
///
/// # Errors
///
/// The first name of the group that is no code or article: every name is a literal of this crate, so the fault is
/// the program's, said when the workbench is listed.
pub(crate) fn tools() -> Result<ToolGroup, KitFault> {
    let mut group = ToolGroup::default();
    let all = [
        cut::tools(),
        corner::tools(),
        offset::tools(),
        mirror::tools(),
        delete::tools(),
        transform::tools(),
        pattern::tools(),
        paste::tools(),
        clip::tools(),
    ];
    for made in all.into_iter().flatten() {
        let built = made?;
        group.tools.push(built.tool);
        group.contracts.push(built.contract);
    }
    Ok(group)
}
