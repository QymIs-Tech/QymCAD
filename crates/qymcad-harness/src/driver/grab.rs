//! A TOOL TAKEN BY A PRESS OF THE VIEW, as a person takes the tools no command row takes: a click on a part of an
//! assembly takes its gizmo there, a press on a point of a sketch or on the label of a dimension carried past the
//! toolkit's threshold takes the drag. A drag stays held between the gestures of a check: the pointer led to a place
//! of the contract is the drag carried there with the button down, Enter is the button let go (the drag's Apply), Esc
//! gives the drag up as a person who changed their mind does - Esc while the button is held, then the button let go.

use egui::Pos2;
use qymcad_tool::{Aim, GrabBy, ToolId};

use super::Driver;
use super::pointer::Button;
use crate::error::DriverError;

/// How far a press is carried before the toolkit takes it for a drag, points: the viewport decides a drag 6 px from the
/// press, so twice that is past it whatever the rounding of the frames.
const GRAB_LEAD: f32 = 12.0;

/// The frames a held drag is carried over to a place: enough for the toolkit to see every step as a move of the drag.
const LEAD_STEPS: u32 = 8;

/// A press of the view that takes a tool: its kind, where, toward which next place a drag is led, the keys held.
#[derive(Clone, Copy, Debug)]
pub struct Press<'a> {
    /// A click or a drag.
    pub by: GrabBy,
    /// Where it is made.
    pub at: &'a Aim,
    /// The next place a drag is led toward; `None` leads it to the right.
    pub toward: Option<&'a Aim>,
    /// The keys held through it (Shift leads a part of an assembly).
    pub keys: egui::Modifiers,
}

impl Driver {
    /// TAKE `tool` BY A PRESS OF THE VIEW at `at` with nothing in hand: a click there, or a press there carried
    /// `GRAB_LEAD` points toward `toward` (to the right when no next place is known) with the button held after.
    ///
    /// # Errors
    /// As [`Driver::aim`]; [`DriverError::NotTaken`] when the tool is not in hand after the press.
    pub fn grab(&mut self, tool: &ToolId, by: GrabBy, at: &Aim, toward: Option<&Aim>) -> Result<(), DriverError> {
        self.grab_with(tool, &Press { by, at, toward, keys: egui::Modifiers::NONE })
    }

    /// TAKE `tool` BY `press`, its keys held through it: for a drag, until its button is let go.
    ///
    /// # Errors
    /// As [`Driver::grab`].
    pub fn grab_with(&mut self, tool: &ToolId, press: &Press<'_>) -> Result<(), DriverError> {
        let Press { by, at, toward, keys } = *press;
        self.put_down()?;
        let from = self.aim(at)?;
        self.held = keys;
        match by {
            GrabBy::Click => {
                self.click(from)?;
                self.held = egui::Modifiers::NONE;
            }
            GrabBy::Drag => {
                let next = match toward {
                    Some(aim) => Some(self.aim(aim)?),
                    None => None,
                };
                let way = next.map(|to| to - from).filter(|way| way.length() > 1.0).unwrap_or(egui::vec2(1.0, 0.0));
                self.press_down(from, Button::Primary);
                self.lead(from + way.normalized() * GRAB_LEAD);
                self.settle()?;
            }
        }
        if self.tool_in_hand().as_ref() == Some(tool) {
            Ok(())
        } else {
            self.let_go_held()?;
            Err(DriverError::NotTaken { tool: tool.clone() })
        }
    }

    /// TAKE `tool` BY THE BUTTON OF A PANEL showing `words`, as a person presses it: a drag held is given up first, and
    /// a tool in hand is left to the press, which replaces it and keeps the selection for the tool taken. Esc would
    /// clear the selection of a tool a click took (the gizmo of a part).
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no such button is on screen; [`DriverError::NotTaken`] when the tool is not in
    /// hand after the press.
    pub fn take_by_panel(&mut self, tool: &ToolId, words: &qymcad_phrase::MessageKey) -> Result<(), DriverError> {
        self.give_up_drag()?;
        let said = self.say_message(words);
        self.press_words(&said)?;
        if self.tool_in_hand().as_ref() == Some(tool) {
            Ok(())
        } else {
            Err(DriverError::NotTaken { tool: tool.clone() })
        }
    }

    /// Whether a drag is held: the button went down on a grab and has not come up.
    #[must_use]
    pub fn dragging(&self) -> bool {
        self.dragged.is_some()
    }

    /// THE HELD DRAG CARRIED to where `aim` lands, a frame a step, the button still down.
    ///
    /// # Errors
    /// As [`Driver::aim`]; [`DriverError::StillBusy`] when the program does not come to rest after.
    pub fn lead_to(&mut self, aim: &Aim) -> Result<(), DriverError> {
        let to = self.aim(aim)?;
        self.lead(to);
        self.settle()
    }

    /// THE HELD DRAG LET GO where the pointer stands: the drag's Apply. Nothing when no drag is held.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after.
    pub fn let_go_held(&mut self) -> Result<(), DriverError> {
        let Some(button) = self.dragged.take() else { return Ok(()) };
        self.press_up(button);
        self.held = egui::Modifiers::NONE;
        self.settle()
    }

    /// The button pressed at `at` and held.
    fn press_down(&mut self, at: Pos2, button: Button) {
        self.rest_over(at);
        self.button_down(button);
        self.dragged = Some(button);
    }

    /// The held button let go.
    fn press_up(&mut self, button: Button) {
        self.button_up(button);
    }

    /// The pointer carried from where it stands to `to` in [`LEAD_STEPS`] even steps, a frame each.
    fn lead(&mut self, to: Pos2) {
        let from = self.pointer.unwrap_or(to);
        for step in 1..=LEAD_STEPS {
            let share = f64::from(step) / f64::from(LEAD_STEPS);
            self.move_to(from.lerp(to, qymcad_math::single(share)));
        }
    }
}
