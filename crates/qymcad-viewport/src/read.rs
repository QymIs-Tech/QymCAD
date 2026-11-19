//! The toolkit's pointer read into the view's own values. The one job owned here: egui's buttons and modifiers as the
//! mouse layouts read them ([`ButtonSet`], [`ModSet`]) and the frame's pointer input; a point crosses at
//! `qymcad_ui::screen_of`, the one edge of the toolkit's points.

use std::time::Duration;

use egui::{InputState, PointerButton};
use qymcad_view::{Began, Button, ButtonSet, Drag, ModSet, Modifier, Over, PointerInput, ScreenRect, ScreenVec};

/// The modifiers as the layouts read them: Ctrl and the command key of a Mac are one.
pub(crate) fn mod_set(m: egui::Modifiers) -> ModSet {
    let mut held = Vec::new();
    if m.shift {
        held.push(Modifier::Shift);
    }
    if m.ctrl || m.command {
        held.push(Modifier::Ctrl);
    }
    if m.alt {
        held.push(Modifier::Alt);
    }
    ModSet::of(&held)
}

/// The three buttons a layout reads.
const BUTTONS: [Button; 3] = [Button::Left, Button::Right, Button::Middle];

/// The toolkit's button of a layout's button.
fn toolkit_button(button: Button) -> PointerButton {
    match button {
        Button::Left => PointerButton::Primary,
        Button::Right => PointerButton::Secondary,
        Button::Middle => PointerButton::Middle,
    }
}

/// The buttons for which `test` holds.
fn buttons(test: impl Fn(PointerButton) -> bool) -> ButtonSet {
    let held: Vec<Button> = BUTTONS.into_iter().filter(|b| test(toolkit_button(*b))).collect();
    ButtonSet::of(&held)
}

/// What the area knows of the gesture before the pointer is read: whether a press began on it and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reading {
    /// The rectangle of the area.
    pub(crate) area: ScreenRect,
    /// Whether the pointer is over the area with no widget laid on top of it there.
    pub(crate) over: Over,
    /// Where the press in progress began, when it began on the area.
    pub(crate) began: Option<Began>,
}

/// The pointer of this frame as the layouts read it.
pub(crate) fn pointer_input(input: &InputState, reading: Reading) -> PointerInput {
    let pointer = &input.pointer;
    let at = pointer.latest_pos().map_or(reading.area.centre(), qymcad_ui::screen_of);
    let held = buttons(|b| pointer.button_down(b));
    let delta = pointer.delta();
    let on_canvas = reading.began.is_some() && !held.is_empty() && pointer.is_decidedly_dragging();
    PointerInput {
        held,
        pressed: buttons(|b| pointer.button_pressed(b)),
        drag: if on_canvas { Drag::OnCanvas } else { Drag::None },
        mods: mod_set(input.modifiers),
        at,
        moved: ScreenVec { x: f64::from(delta.x), y: f64::from(delta.y) },
        wheel: f64::from(input.smooth_scroll_delta().y),
        over: if pointer.has_pointer() { reading.over } else { Over::Elsewhere },
        began: reading.began.unwrap_or(Began::OnEmpty),
        now: Duration::from_secs_f64(input.time.max(0.0)),
    }
}
