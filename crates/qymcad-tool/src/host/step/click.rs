//! A click, a press or a release of the tool in hand: the pick taken, the keyboard owed to the box, then the draft
//! applied when the click completes it, or why it cannot be said.

use super::{
    Completes, Flow, HeldTool, HostEffect, HostView, Pick, Product, PutDownWhy, Stage, Took, ToolHost,
    applies_on_click, box_left_untouched, enter, handed_over, leave_box, lets_apply, refresh, refusal_told, take,
    take_pick, wanted_notice,
};
use crate::FieldEntry;
use crate::SlotKey;

/// What a click took, for whether it owes the keyboard to the box: the values of the slots and the entries of the
/// fields.
#[derive(PartialEq)]
struct Taken {
    /// What the slots hold.
    slots: std::collections::BTreeMap<SlotKey, crate::SlotFill>,
    /// What the fields hold.
    fields: std::collections::BTreeMap<crate::FieldKey, FieldEntry>,
}

impl Taken {
    fn of(state: &crate::ToolState) -> Taken {
        Taken { slots: state.slots.clone(), fields: state.fields.clone() }
    }
}

/// A click, a press or a release: the pick taken, then the draft applied when the click completes it - a drawing
/// that lays on its last click (no Enter), a pick the tool says finishes it, the release of a drag whatever the
/// release took (one step for the drag).
pub(super) fn clicked(host: &mut ToolHost, pick: &Pick, view: &HostView<'_>, completes: Completes) -> Vec<HostEffect> {
    if let Some(held) = host.held.as_mut() {
        held.in_drag = held.in_drag.after(pick.gesture);
    }
    let picks_before = host.held.as_ref().map(|held| Taken::of(&held.state));
    let took = take_pick(host, pick, view);
    owe_keyboard(host, &took, picks_before.as_ref());
    let mut effects = match &took {
        Took::Changed | Took::Finished => refresh::refresh(host, view),
        Took::Nothing => Vec::new(),
        Took::HandedOver(over) => return handed_over((**over).clone()),
        Took::Informed(notice) => return vec![HostEffect::Say(notice.clone())],
    };
    let Some(held) = host.held.as_ref() else {
        return effects;
    };
    // a pick that finishes a box of a shape left untouched closes it as Enter does, nothing laid
    if took == Took::Finished && box_left_untouched(held) {
        effects.extend(leave_box(host, view));
        return effects;
    }
    match after_click(held, &took, completes, &effects) {
        AfterClick::Apply => effects.extend(apply_click(host, view)),
        AfterClick::SayWhy => effects.extend(finish_refused(host, completes)),
        AfterClick::Nothing => {}
    }
    effects
}

/// A PICK TAKEN GIVES THE KEYBOARD BACK TO THE BOX: the click in the view took it from the field, and the next number
/// is typed there. Reported behaviour: an extrusion's contour picked, the size could not be typed - no caret in the
/// field. A drawing is left out: its box comes up when its shape is laid, and each click of it is a corner, not a pick;
/// a click that changes neither a pick nor a field (a tool marking itself clicked) leaves the keyboard where it is
/// typing, one that fills the fields (a datum point at a vertex) brings it.
fn owe_keyboard(host: &mut ToolHost, took: &Took, before: Option<&Taken>) {
    let picks_changed = host.held.as_ref().map(|held| Taken::of(&held.state)).as_ref() != before;
    if *took == Took::Changed
        && picks_changed
        && let Some(held) = host.held.as_mut()
        && held.tool.keyboard_at_box() != crate::BoxKeyboard::Stays
        && !matches!(held.tool.spec().flow, Flow::Drawing(_))
    {
        held.first_field = super::super::KeyboardOwed::Owed;
    }
}

/// What a click does once its pick is taken.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AfterClick {
    /// The draft applied.
    Apply,
    /// Why it cannot apply said: a finishing pick or a drag let go on a draft that cannot.
    SayWhy,
    /// Nothing more.
    Nothing,
}

/// What a click does after its pick, as its flow, its finish and the stage of the draft say; a click whose refresh
/// already hands a step to the session applies nothing more.
fn after_click(held: &HeldTool, took: &Took, completes: Completes, effects: &[HostEffect]) -> AfterClick {
    let finishes = completes == Completes::Always || *took == Took::Finished;
    let applies = finishes || (*took == Took::Changed && applies_on_click(held));
    let ready = lets_apply(held);
    let applying = effects.iter().any(steps_the_tool);
    if applies && ready && !applying {
        AfterClick::Apply
    } else if finishes {
        AfterClick::SayWhy
    } else {
        AfterClick::Nothing
    }
}

/// The draft applied by its click: a draft that changes no document (a view, a copy put on the clipboard) as Enter
/// does it, an operation handed to the session.
fn apply_click(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let counter = &host.numbers;
    let Some(held) = host.held.as_mut() else { return Vec::new() };
    if matches!(held.product, Some(Product::View(_) | Product::Clip(_))) {
        enter(host, view)
    } else {
        refresh::apply(held, counter)
    }
}

/// A drag let go, or a finishing pick, on a draft that cannot apply says why, as Enter does: it is never silently
/// lost. A drag tool has nothing to wait for once its drag is let go: it is put down, and why it laid nothing is said
/// on the board, so the next press of the view is not taken by a tool the person never chose.
fn finish_refused(host: &mut ToolHost, completes: Completes) -> Vec<HostEffect> {
    let mut effects = Vec::new();
    let Some(held) = host.held.as_mut() else { return effects };
    say_why_not(held);
    if completes == Completes::Always && held.tool.spec().flow == Flow::Drag {
        let told = std::mem::take(&mut held.told);
        effects.extend(told.into_iter().map(HostEffect::Say));
        effects.extend(take::put_down(host, PutDownWhy::Cancelled));
    }
    effects
}

/// Why the draft cannot apply, told once: what it waits for, or why it is refused.
fn say_why_not(held: &mut HeldTool) {
    if held.told.is_empty() {
        match &held.stage {
            Stage::Waiting { wanted } => {
                held.told = vec![wanted_notice(wanted, held.tool.spec(), &held.state, &held.derived)];
            }
            Stage::Refused { refusal, at } => {
                held.told = vec![refusal_told(held.tool.spec(), &held.derived, refusal, at)];
            }
            Stage::Checking { .. } | Stage::Ready { .. } | Stage::Applying { .. } => {}
        }
    }
}

/// Whether an effect hands a request to the session as the step of the tool: an Apply, or the finish of the gesture a
/// draft was laid in.
pub(super) fn steps_the_tool(effect: &HostEffect) -> bool {
    matches!(effect, HostEffect::Apply(_) | HostEffect::Gesture(super::super::GestureJob::Finish(_)))
}
