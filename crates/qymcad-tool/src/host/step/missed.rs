//! A click on nothing or beside what the tool takes, and the words of the event before forgotten.

use qymcad_notice::Notice;
use qymcad_pick::Hit;

use super::{HeldTool, HostEffect, ToolEvent};

/// The words of the last event forgotten on every event but the pointer's, the frame's and an offer said.
pub(super) fn forget_told(held: &mut HeldTool, event: &ToolEvent) {
    if !matches!(
        event,
        ToolEvent::Hover(_)
            | ToolEvent::DragStep(_)
            | ToolEvent::Frame(_)
            | ToolEvent::OfferSaid(_)
            | ToolEvent::RowPointed(_)
    ) {
        held.told.clear();
    }
}

/// A click on nothing is no fault: the tool says its own words for it where it has some (the sketch tool asks for a
/// plane), else nothing. Reported behaviour: after a click on the empty view the status line said in red that the
/// tool did not take what was clicked, and kept saying it while the pointer stood still.
pub(super) fn missed(held: &mut HeldTool) -> Vec<HostEffect> {
    let own = held.tool.hooks().and_then(|hooks| hooks.missed(&held.state));
    held.told = own.iter().map(|refusal| Notice::of(refusal)).collect();
    Vec::new()
}

/// A click beside what the tool takes: its own words for that, else its words for a click on nothing.
pub(super) fn missed_beside(held: &mut HeldTool, hit: &Hit) -> Vec<HostEffect> {
    let own = held.tool.hooks().and_then(|hooks| hooks.beside(&held.state, hit).or_else(|| hooks.missed(&held.state)));
    held.told = own.iter().map(|refusal| Notice::of(refusal)).collect();
    Vec::new()
}
