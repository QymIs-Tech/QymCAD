//! WHAT THE MENU OF AN OPERATION'S ROW ASKS OF THE DOCUMENT, as the released menu did it: the rollback bar of its part
//! right below the operation, right above it (the bar dragged and let go there) or back at the end, the operation
//! switched off or on, the operation moved one row up or down among the operations of its part.

use qymcad_doc::{BarAt, DocView, FeatureKind, Id, Node, NodePlace, NodeState, held_by};
use qymcad_ops::{NodeStateChange, OpRequest, Reorder, TimelineOp};

/// An entry of the menu of an operation's row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeMenu {
    /// The rollback bar of its part right below the operation: it and every operation of the part above it are built.
    RollbackHere,
    /// The rollback bar of its part right above the operation: every node of the part before it in the order of
    /// building is built, it and the nodes of the part after it are not. Where the bar dragged in the tree is let go
    /// above an operation's row.
    BarAbove,
    /// The rollback bar of its part back below every operation of the part.
    ClearRollback,
    /// The operation switched off.
    SwitchOff,
    /// The operation switched on again.
    SwitchOn,
    /// The operation one row up among the operations of its part.
    MoveUp,
    /// The operation one row down among the operations of its part.
    MoveDown,
}

/// THE REQUEST an entry of the menu of `node`'s row makes; `None` when it has nothing to do (no row above to pass, no
/// row below, a node gone). An operation moved up goes right before the operation above it (after whatever stands
/// before that one in its part, or first); moved down, right after the operation below it. A sketch or a datum is no
/// row of the operations and is not passed over: it keeps its place.
#[must_use]
pub fn node_menu_request(view: &DocView<'_>, node: Id<Node>, entry: NodeMenu) -> Option<OpRequest> {
    let timeline = view.timeline();
    let part = timeline.node(node)?.part;
    let op = match entry {
        NodeMenu::RollbackHere => TimelineOp::SetBar(BarAt::After(node)),
        NodeMenu::BarAbove => {
            // the bar of the part: right below the node of the part before this one, or at the start of the part
            let before = timeline.in_order().take_while(|n| n.id != node).filter(|n| n.part == part).last();
            TimelineOp::SetBar(before.map_or(BarAt::StartOf(part), |n| BarAt::After(n.id)))
        }
        NodeMenu::ClearRollback => TimelineOp::SetBar(BarAt::EndOf(part)),
        NodeMenu::SwitchOff => TimelineOp::SetState(NodeStateChange { node, state: NodeState::Suppressed }),
        NodeMenu::SwitchOn => TimelineOp::SetState(NodeStateChange { node, state: NodeState::Active }),
        NodeMenu::MoveUp | NodeMenu::MoveDown => {
            let in_part: Vec<&Node> = timeline.in_order().filter(|n| n.part == part).collect();
            let at = in_part.iter().position(|n| n.id == node)?;
            let operation = |n: &&Node| held_by(&n.kind).is_none() && !matches!(n.kind, FeatureKind::CompPattern(_));
            let to = if entry == NodeMenu::MoveUp {
                let above = in_part[..at].iter().rposition(operation)?;
                above.checked_sub(1).map_or(NodePlace::AtStart, |before| NodePlace::After(in_part[before].id))
            } else {
                let below = in_part[at + 1..].iter().position(operation)? + at + 1;
                NodePlace::After(in_part[below].id)
            };
            TimelineOp::Reorder(Reorder { node, to })
        }
    };
    Some(OpRequest::Timeline(op))
}
