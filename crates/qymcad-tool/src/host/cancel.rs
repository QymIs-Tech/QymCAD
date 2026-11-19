//! The Cancel button of a tool: a box at the geometry closed with the tool kept, or the tool put down.

use std::sync::Arc;

use super::{HostEffect, HostView, Keyboard, PutDownWhy, ToolHost, take};
use crate::{Back, BoxCancel, OpKind, ProductKind};

/// The Cancel button, of the bar or of the box at the geometry. A tool of the sketch with a box standing does what Esc's
/// step back does - the box goes and the tool stays in hand, as the released sketch's Cancel closed the box of a shape
/// drawn, of "Fillet all" or of a dimension's label and kept the tool, unless the tool says its box's Cancel puts it
/// down (the released turn's box: silently; the released pattern: saying it is cancelled); any other tool, and a tool
/// of the sketch with no box, is put down, as the released Cancel of a command of the Part put the command down.
pub(super) fn pressed(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let tool = Arc::clone(&held.tool);
    let spec = tool.spec();
    let boxed = super::boxed(spec, &held.state, &held.derived);
    if boxed == super::Boxed::Closed || !makes_sketch(&spec.product) {
        return take::put_down(host, PutDownWhy::Closed);
    }
    match held.derived.box_cancel {
        BoxCancel::PutDown => return take::put_down(host, PutDownWhy::Dismissed),
        BoxCancel::Cancelled => return take::put_down(host, PutDownWhy::Cancelled),
        BoxCancel::StepBack => {}
    }
    held.keyboard = Keyboard::Free;
    match tool.back(&held.state) {
        // a step back that finishes (the dimension's label put, kept as the released tool kept it) is Esc's too
        Back::Released(_) | Back::Replace(_) | Back::Finish(_) => super::step::esc(host, view),
        Back::Nothing => take::put_down(host, PutDownWhy::Closed),
    }
}

/// Whether a tool makes a change of a sketch, alone or among other kinds.
fn makes_sketch(product: &ProductKind) -> bool {
    match product {
        ProductKind::Operation(kind) => *kind == OpKind::Sketch,
        ProductKind::Several(set) => set.kinds().iter().any(makes_sketch),
        ProductKind::Section(_) | ProductKind::View | ProductKind::Clip | ProductKind::Nothing => false,
    }
}
