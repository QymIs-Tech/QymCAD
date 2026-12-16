//! The pointer followed by the tool in hand: resting, moving, dragged, or standing while the view is drawn for a tool
//! that animates. The one job owned here: what the tool answers of the pointer is put into the hand - the ghost to
//! draw, and the state the pointer moves it to with the stage worked out again, so the preview follows the side of
//! an offset as it follows a value typed.

use super::{FrameTick, HeldTool, HostEffect, HostView, ToolHost, refresh};
use crate::{Animates, Follow, Gesture, Moved, Pick};

/// The longest time one frame moves what is played: ten frames a second, about the slowest a movement is still seen as
/// one. A frame that stalled longer (a rebuild, a window dragged) moves it no further, so nothing leaps.
const LONGEST_FRAME: std::time::Duration = std::time::Duration::from_millis(100);

/// The pointer followed: the ghost kept to draw; a state the pointer moved the tool to put in, the stage worked out
/// again. A state equal to the one held changes nothing, so a pointer resting asks no preview.
pub(super) fn followed(host: &mut ToolHost, pick: &Pick, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    match held.tool.pointer(&held.state, pick, &view.read()) {
        Follow::Moves(moved) => {
            let Moved { state, ghost } = *moved;
            held.follow = Follow::Ghost(ghost);
            if state == held.state {
                return Vec::new();
            }
            held.state = state;
            refresh::refresh(host, view)
        }
        shown @ (Follow::Nothing | Follow::Ghost(_)) => {
            held.follow = shown;
            Vec::new()
        }
    }
}

/// The pointer followed while Apply runs: the ghost drawn, the state kept as it went to the session.
pub(super) fn ghost_only(held: &mut HeldTool, pick: &Pick, view: &HostView<'_>) {
    held.follow = match held.tool.pointer(&held.state, pick, &view.read()) {
        Follow::Moves(moved) => Follow::Ghost(moved.ghost),
        shown @ (Follow::Nothing | Follow::Ghost(_)) => shown,
    };
}

/// A frame of the view: followed as the pointer is, for a tool that animates; nothing for any other.
pub(super) fn frame(host: &mut ToolHost, tick: FrameTick, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(pick) = host.held.as_ref().and_then(|held| frame_pick(held, tick)) else {
        return Vec::new();
    };
    followed(host, &pick, view)
}

/// The pick a frame gives the tool in hand, marked with the time since the frame before, at most [`LONGEST_FRAME`];
/// `None` for a tool that does not animate.
pub(super) fn frame_pick(held: &HeldTool, tick: FrameTick) -> Option<Pick> {
    (held.derived.animates == Animates::EveryFrame)
        .then_some(Pick { gesture: Gesture::Frame { since: tick.since.min(LONGEST_FRAME) }, ..tick.pointer })
}
