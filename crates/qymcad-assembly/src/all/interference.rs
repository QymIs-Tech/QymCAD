//! The interference check: the bodies of different components that intersect each other, counted ("Interferences:
//! N") on the panel of joints while the switch of the path bar `interference` is on. The group holds no tool: the
//! check is a switch of what is shown, not a step of a tool. The count is a fact of the derived data
//! ([`qymcad_ops::DerivedFacts::clashes`]) the panel reads through its [`qymcad_tool::BenchView`]. Lighting whole
//! bodies in red is the scene's: an overlay of a tool fills faces it names, and the facts of a body name none of its
//! faces.

use crate::common::ToolGroup;

/// The tools of the group and their contracts: none.
pub(crate) fn group() -> ToolGroup {
    ToolGroup::default()
}
