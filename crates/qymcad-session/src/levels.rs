//! THE VIEW OF EACH LEVEL OF THE COMPONENT TREE kept for the way back, as the released step kept one view per level
//! (`step_into`, `nav_stash`): a step into a direct child puts the 3D view of the level aside, a step back gives it
//! back, a jump across levels keeps none. The one job owned here: where in the views put aside a level's view goes and
//! comes back from, beside a sketch open or a tool's loan.

use qymcad_doc::{AnyId, ItemRef, world_by};
use qymcad_view::{KeepReason, KeptView, View, ViewState};

use crate::host::DocHost;

/// The view of the level left behind kept for the way back: a step into a direct child puts the 3D view of the level
/// aside and goes on showing what is shown, a turn in progress going on. Under a sketch open or a tool's loan the 3D
/// view of the level is the one they keep, and the level's entry goes under theirs, so closing the sketch or giving
/// the loan back still returns their view and leaving the level still returns its own.
pub(crate) fn keep_level(view: &mut ViewState) {
    let under = view.kept.iter().position(|kept| kept.reason != KeepReason::StepInto);
    let level = under.and_then(|at| view.kept.get(at)).map_or(view.view, |kept| kept.view);
    let entry = KeptView { reason: KeepReason::StepInto, view: level };
    match under {
        Some(at) => view.kept.insert(at, entry),
        None => view.kept.push(entry),
    }
}

/// The view of the level stepped back to given back: shown again when nothing was put aside over it; under a sketch
/// open or a tool's loan it becomes the view they return to, and they keep theirs on screen until they end.
pub(crate) fn leave_level(view: &mut ViewState) {
    let Some(at) = view.kept.iter().rposition(|kept| kept.reason == KeepReason::StepInto) else { return };
    if at + 1 == view.kept.len() {
        let _back = view.leave(KeepReason::StepInto);
        return;
    }
    let level = view.kept.remove(at);
    if let Some(over) = view.kept.get_mut(at) {
        over.view = level.view;
    }
}

/// A change of the level worked in: the path before it and the path after it.
pub(crate) struct LevelMove<'p> {
    /// The path before.
    pub(crate) from: &'p qymcad_ops::ContextPath,
    /// The path after.
    pub(crate) to: &'p qymcad_ops::ContextPath,
}

/// THE WAYS BACK FOLLOW A CHANGE OF THE LEVEL WORKED IN, by a step of the person or by none (an undo, a redo, a level
/// gone, a component brought in): a step into a direct child keeps the view to come back to, a step up gives back the
/// views of the levels left, a jump across levels keeps none, as the released step did (`step_into`, `nav_stash`).
/// Reported behaviour: an undo at the root of a sketch laid in a part put the person back in the part, and leaving it
/// kept the part's view on screen.
pub(crate) fn levels_moved(view: &mut ViewState, change: &LevelMove<'_>) {
    let from = change.from.components();
    let to = change.to.components();
    if from == to {
        return;
    }
    if to.len() == from.len() + 1 && to.starts_with(from) {
        keep_level(view);
    } else if from.starts_with(to) {
        for _ in to.len()..from.len() {
            leave_level(view);
        }
    } else {
        view.kept.retain(|kept| kept.reason != KeepReason::StepInto);
    }
}

/// THE 3D VIEW OF THE LEVEL WORKED IN SEATED IN ITS FRAME ([`qymcad_view::Camera::seat_in`]): the view shown and the
/// ones a sketch open or a tool's loan keep for the level, in the frame of the component worked in as the assembly
/// stands solved. Asked after a step into a level and after every rebuild or solve, so a frame moved without a step
/// (an undo, the solve of the parent assembly, a file brought in) carries the view with it; a frame that did not move
/// changes nothing. A part stepped into stands on screen as at its zero and turns about its own axes,
/// as the released window drew the bodies of the component worked in by its frame (`body_display_transform`); the
/// views kept for the way back stay in the frames of their own levels, and the view of an add-on in the frame it asks
/// ([`crate::SectionView::Seated`]).
pub(crate) fn seat_level(host: &mut DocHost) {
    let view = host.history.shown().view();
    let level = ItemRef::Record(AnyId::Component(qymcad_ops::component_worked_in(view, &host.context)));
    let Ok(frame) = world_by(&view, level, host.derived.assembly()) else { return };
    // the view of an add-on - the one shown over the view of the CAD put aside for it, and what a tool's loan keeps of
    // it - stands in the frame the add-on asks
    let section = host.view.kept.iter().rposition(|kept| kept.reason == KeepReason::Section);
    let own = host.section_seat.unwrap_or(frame);
    let shown = if section.is_some() { own } else { frame };
    if let View::Space(camera) = &mut host.view.view {
        camera.seat_in(shown);
    }
    for (at, kept) in host.view.kept.iter_mut().enumerate().filter(|(_, kept)| kept.reason != KeepReason::StepInto) {
        if let View::Space(camera) = &mut kept.view {
            camera.seat_in(if section.is_some_and(|section| at > section) { own } else { frame });
        }
    }
}
