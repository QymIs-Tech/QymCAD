//! A reference into another component broken: what read it is frozen on what it read last and no longer follows its
//! neighbour. The group holds no tool: the break is one button per reference on the program's card of a component,
//! a request with nothing to pick or type.

use crate::common::ToolGroup;

/// The tools of the group and their contracts: none.
pub(crate) fn group() -> ToolGroup {
    ToolGroup::default()
}
