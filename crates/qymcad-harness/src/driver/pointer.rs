//! THE POINTER: it comes over a place, rests there, and presses and lets go, each in a frame of its own - the toolkit
//! tells a click from a drag and a double click from two clicks by what it saw in the frames before, so a gesture
//! given in one frame is a gesture no person makes.
//!
//! Two presses meant apart are at least [`APART`] apart on the driver's clock. A double click is two clicks four frames
//! apart, well inside the time the toolkit allows one.

use super::Driver;
use crate::error::DriverError;

/// The least time between two presses meant apart, seconds. The toolkit takes two clicks less than 0.3 s apart for a
/// double click, and the old probes found a third press within 0.6 s of a double click read as part of it (a triple
/// click); one second clears both.
const APART: f64 = 1.0;

/// The frames the pointer rests over a place before it presses: the frame it arrives in (the toolkit hovers what is
/// under it there) and one more (what lights up on hover is drawn, and its place known).
const REST_FRAMES: u32 = 2;

/// The steps of a drag when a check names none: enough that the toolkit sees a drag past its threshold of a few
/// points before the button comes up.
const DRAG_STEPS: u32 = 8;

/// A button of the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// The first button: select, pick, press.
    Primary,
    /// The second button: the menu of what is under the pointer.
    Secondary,
    /// The wheel's button.
    Middle,
}

impl Button {
    fn of(self) -> egui::PointerButton {
        match self {
            Button::Primary => egui::PointerButton::Primary,
            Button::Secondary => egui::PointerButton::Secondary,
            Button::Middle => egui::PointerButton::Middle,
        }
    }
}

/// A DRAG: the button pressed at `from`, carried to `to` in even steps a frame each, and let go there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragPath {
    /// Where the button goes down.
    pub from: egui::Pos2,
    /// Where it comes up.
    pub to: egui::Pos2,
    /// The button.
    pub button: Button,
    /// The frames of the way; none takes the driver's own number.
    pub steps: Option<u32>,
}

impl Driver {
    /// The pointer comes to `at`, in a frame.
    pub fn move_to(&mut self, at: egui::Pos2) {
        self.pointer = Some(at);
        self.frame(vec![egui::Event::PointerMoved(at)]);
    }

    /// The pointer comes to `at` and rests there.
    pub fn rest_over(&mut self, at: egui::Pos2) {
        self.move_to(at);
        for _ in 1..REST_FRAMES {
            self.frame(Vec::new());
        }
    }

    /// `button` goes down or comes up where the pointer stands, in a frame of its own. A press waits until it is
    /// [`APART`] from the last.
    fn button(&mut self, button: Button, state: Press) {
        let Some(at) = self.pointer else { return };
        if state == Press::Down {
            self.clock = self.clock.max(self.last_press + APART);
            self.last_press = self.clock;
        }
        self.frame(vec![pressing(at, button, state, self.held)]);
    }

    /// `button` goes down where the pointer stands, in a frame of its own.
    pub(super) fn button_down(&mut self, button: Button) {
        self.button(button, Press::Down);
    }

    /// `button` comes up where the pointer stands, in a frame of its own.
    pub(super) fn button_up(&mut self, button: Button) {
        self.button(button, Press::Up);
    }

    /// CLICK THE FIRST BUTTON at `at`, then let the program come to rest.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the click.
    pub fn click(&mut self, at: egui::Pos2) -> Result<(), DriverError> {
        self.click_with(at, Button::Primary)
    }

    /// CLICK `button` at `at`, then let the program come to rest.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the click.
    pub fn click_with(&mut self, at: egui::Pos2, button: Button) -> Result<(), DriverError> {
        self.click_now(at, button);
        self.settle()
    }

    /// CLICK `button` at `at` and nothing more: the program is not waited for, so the click lands while a job it
    /// started before still runs (a menu opened and a save asked while a rebuild runs).
    pub fn click_now(&mut self, at: egui::Pos2, button: Button) {
        self.rest_over(at);
        self.button(button, Press::Down);
        self.button(button, Press::Up);
    }

    /// CLICK `at` WITH `modifiers` HELD (Shift adds to a selection), then let the program come to rest.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the click.
    pub fn click_holding(&mut self, at: egui::Pos2, modifiers: egui::Modifiers) -> Result<(), DriverError> {
        let before = self.held;
        self.held = modifiers;
        let clicked = self.click(at);
        self.held = before;
        clicked
    }

    /// DOUBLE-CLICK THE FIRST BUTTON at `at`: the pointer rests over it, then presses and lets go twice, each in a frame
    /// of its own - four frames, well inside the time the toolkit allows a double click. The next press waits
    /// a second after it.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the double click.
    pub fn double_click(&mut self, at: egui::Pos2) -> Result<(), DriverError> {
        self.rest_over(at);
        self.button(Button::Primary, Press::Down);
        self.button(Button::Primary, Press::Up);
        self.frame(vec![pressing(at, Button::Primary, Press::Down, self.held)]);
        self.last_press = self.clock;
        self.frame(vec![pressing(at, Button::Primary, Press::Up, self.held)]);
        self.settle()
    }

    /// DRAG along `path`: pressed, carried over in even steps a frame each, let go; then the program comes to rest.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the drag.
    pub fn drag(&mut self, path: &DragPath) -> Result<(), DriverError> {
        self.rest_over(path.from);
        self.button(path.button, Press::Down);
        self.carry(path, |_| {});
        self.button(path.button, Press::Up);
        self.settle()
    }

    /// DRAG along `path` WITH `modifiers` HELD through it all (Shift takes a part of an assembly), then let the program
    /// come to rest.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the drag.
    pub fn drag_holding(&mut self, path: &DragPath, modifiers: egui::Modifiers) -> Result<(), DriverError> {
        let before = self.held;
        self.held = modifiers;
        let dragged = self.drag(path);
        self.held = before;
        dragged
    }

    /// DRAG along `path` as [`Driver::drag`] does with `modifiers` held, `seen` called after every frame of the way
    /// with the button still held: what the window shows while the hand moves, not only where it is let go - the scene
    /// of the view as well ([`Driver::view`]).
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the drag.
    pub fn drag_seen(
        &mut self,
        path: &DragPath,
        modifiers: egui::Modifiers,
        seen: impl FnMut(&mut Driver),
    ) -> Result<(), DriverError> {
        let before = self.held;
        self.held = modifiers;
        let dragged = self.drag_watched(path, seen);
        self.held = before;
        dragged
    }

    /// The pointer carried from `path.from` to `path.to` in even steps, a frame each, the buttons held as they are;
    /// `each` runs after every step.
    fn carry(&mut self, path: &DragPath, mut each: impl FnMut(&mut Driver)) {
        let steps = path.steps.unwrap_or(DRAG_STEPS).max(1);
        for step in 1..=steps {
            let share = f64::from(step) / f64::from(steps);
            self.move_to(path.from.lerp(path.to, qymcad_math::single(share)));
            each(self);
        }
    }

    /// The drag of [`Driver::drag_seen`] with the modifiers as they are held.
    fn drag_watched(&mut self, path: &DragPath, mut seen: impl FnMut(&mut Driver)) -> Result<(), DriverError> {
        self.rest_over(path.from);
        self.button(path.button, Press::Down);
        self.carry(path, |driver| {
            Self::frame_time();
            seen(driver);
        });
        self.button(path.button, Press::Up);
        self.settle()
    }

    /// THE WHEEL turned `lines` lines (up is positive) with the pointer at `at`.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the turn.
    pub fn wheel(&mut self, at: egui::Pos2, lines: f32) -> Result<(), DriverError> {
        self.rest_over(at);
        self.frame(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, lines),
            phase: egui::TouchPhase::Move,
            modifiers: self.held,
        }]);
        self.settle()
    }
}

/// WHERE A WIDGET IS WHEELED TO by [`Driver::wheeled_into_sight`]: its words, the part of the screen it must stand in
/// whole, and the point the wheel is turned over - the part that scrolls, as a person turns it over a long page.
#[derive(Clone, Copy, Debug)]
pub struct Sight<'a> {
    /// The words of the widget.
    pub words: &'a str,
    /// Where it must stand whole; of several alike across it, the one nearest its middle is wheeled to.
    pub within: egui::Rect,
    /// Where the pointer turns the wheel.
    pub over: egui::Pos2,
}

/// The most turns of the wheel that bring a widget into sight: a card of some forty rows wheeled a line at a time.
const SIGHT_TURNS: u32 = 40;

/// The points one line of the wheel scrolls, near enough: the toolkit's line is some forty points of a list.
const LINE_POINTS: f32 = 40.0;

/// The most lines of one turn, so a turn never overshoots a widget far off by a whole page and back.
const MOST_LINES: f32 = 5.0;

impl Driver {
    /// THE WIDGET OF `sight.words` WHEELED INTO SIGHT: the wheel turned over `sight.over` by the lines that bring the
    /// widget nearest the middle of `sight.within` to it, until it stands there whole; its place then.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no widget across `sight.within` shows the words, or none comes into it.
    pub fn wheeled_into_sight(&mut self, sight: &Sight<'_>) -> Result<egui::Rect, DriverError> {
        let within = sight.within;
        let off = |rect: &egui::Rect| (rect.center().y - within.center().y).abs();
        for _turn in 0..SIGHT_TURNS {
            let found = self.widgets(sight.words).into_iter().filter_map(|node| node.bounds);
            let across = found.filter(|rect| within.x_range().contains(rect.center().x));
            let Some(rect) = across.min_by(|one, other| off(one).total_cmp(&off(other))) else { break };
            if within.contains_rect(rect) {
                return Ok(rect);
            }
            // a gap under one line is still a line: a widget half out is brought in, not left
            let gap = (within.center().y - rect.center().y) / LINE_POINTS;
            self.wheel(sight.over, gap.signum() * gap.abs().round().clamp(1.0, MOST_LINES))?;
        }
        Err(DriverError::NoSuchWords { words: sight.words.to_owned() })
    }
}

/// Whether a button goes down or comes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Down,
    Up,
}

/// The event of `button` going down or up at `at`.
fn pressing(at: egui::Pos2, button: Button, state: Press, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::PointerButton { pos: at, button: button.of(), pressed: state == Press::Down, modifiers }
}

impl Driver {
    /// A DRAG GIVEN UP: pressed at `path.from`, carried to `path.to` as [`Driver::drag`] carries it, Esc pressed
    /// while the button is still held, and only then let go - what a person does who changed their mind mid-way.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the drag.
    pub fn drag_given_up(&mut self, path: &DragPath) -> Result<(), DriverError> {
        self.rest_over(path.from);
        self.button(path.button, Press::Down);
        self.carry(path, |_| {});
        self.key_now(egui::Key::Escape, egui::Modifiers::NONE);
        self.button(path.button, Press::Up);
        self.settle()
    }
}

impl Driver {
    /// A CHORD DRAG: `path.button` pressed at `path.from`, `with` pressed beside it in the next frame, both carried to
    /// `path.to` in even steps and let go together - the move of the view some layouts make with two buttons.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the drag.
    pub fn chord_drag(&mut self, path: &DragPath, with: Button) -> Result<(), DriverError> {
        self.rest_over(path.from);
        self.button(path.button, Press::Down);
        self.button(with, Press::Down);
        self.carry(path, |_| {});
        self.button(with, Press::Up);
        self.button(path.button, Press::Up);
        self.settle()
    }
}
