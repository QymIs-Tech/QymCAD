//! The tools of the Assembly, one module per group. The one job owned here: gather what every group hands over into
//! one record for the registration, so a new group is one line here and nothing else.
//!
//! - `components`: a new part, a new subassembly, a component inserted from a file (actions of the workbench); the
//!   insert tool, which reopens a part copying another one.
//! - `pattern`: the linear and circular pattern of components, one node, reopened from the tree.
//! - `mirror`: the mirrored copy of a part into a new part through any plane, one node, reopened from the tree.
//! - `section`: the section of the view by any plane, offset and tilted.
//! - `joint`: the joint of every kind, its anchors, its hold, the values and limits of its slots and the numbers of its
//!   ends, reopened from its row with its ends, all of it one step; a freedom played over its range.
//! - `ground`: a component fixed or freed by a click.
//! - `group`, `width`, `tangent`: the mates that are no joint of a pair of connectors, each reopened from its row.
//! - `relation`: a relation between the freedoms of two joints, reopened from its row.
//! - `connector`: a connector made on its own with its numbers, reopened from its row.
//! - `interference`: the check of components that intersect each other (no tool: see the module).
//! - `break_ref`: a reference into another component broken (a button of the card, no tool).
//! - `drag`: a body of a part dragged with nothing in hand: the part, or the mechanism holding it, pulled toward the
//!   pointer and laid on release, one step.
//! - `gizmo`: the arrows and rings of a component clicked: a drag of one shifts or turns the component, laid on
//!   release, one step; a number typed at one is a step of the same kind.

pub(crate) mod break_ref;
pub(crate) mod components;
pub(crate) mod connector;
pub(crate) mod drag;
pub(crate) mod gizmo;
pub(crate) mod ground;
pub(crate) mod group;
pub(crate) mod interference;
pub(crate) mod joint;
mod kit;
pub(crate) mod mirror;
pub(crate) mod pattern;
pub(crate) mod relation;
pub(crate) mod section;
pub(crate) mod tangent;
pub(crate) mod width;

use crate::common::ToolGroup;

/// Every group's tools, contracts and faults, in the order of the bar.
pub(crate) fn groups() -> ToolGroup {
    let mut all = ToolGroup::default();
    for one in [
        components::group(),
        pattern::group(),
        mirror::group(),
        section::group(),
        joint::group(),
        ground::group(),
        group::group(),
        width::group(),
        tangent::group(),
        relation::group(),
        connector::group(),
        interference::group(),
        break_ref::group(),
        drag::group(),
        gizmo::group(),
    ] {
        all.tools.extend(one.tools);
        all.contracts.extend(one.contracts);
        all.faults.extend(one.faults);
        all.grabs.extend(one.grabs);
    }
    all
}
