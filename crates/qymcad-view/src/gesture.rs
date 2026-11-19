//! The pointer as navigation reads it, the matching of a frame's pointer against a layout's table, and the typed state
//! of a gesture in progress: the pivot taken once per turn, the point grabbed by a pan, the frame's start, the latches
//! of the layouts that have them. The one job owned here: which navigation the pointer makes this frame.

use std::time::Duration;

use qymcad_math::Point3;

use crate::nav::{
    Button, ButtonSet, Gesture, Latch, ModSet, NavAction, NavRow, NavTable, Press, Sideways, Start, Wheel,
};
use crate::{ScreenPoint, ScreenVec, ZoomSteps};

/// The left button held this far still, in points, is still a press; past it, it is a drag.
const HOLD_STILL: f64 = 6.0;
/// How long the left button is held still before the hold latch takes: 0.9 of the system's 0.7 s.
const HOLD_TIME: Duration = Duration::from_millis(630);
/// A click of the left or right button under the middle one quicker than this latches the zoom; a double click is
/// slower.
const LATCH_CLICK: Duration = Duration::from_millis(500);

/// Whether a drag is in progress on the canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drag {
    /// No drag, or one that began elsewhere (a window dragged by its title bar moves the pointer too).
    None,
    /// A drag that began on the canvas.
    OnCanvas,
}

/// Whether the pointer is over the canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Over {
    /// Over the canvas.
    Canvas,
    /// Elsewhere.
    Elsewhere,
}

/// Where the drag in progress began.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Began {
    /// On the model.
    OnModel,
    /// On empty space.
    OnEmpty,
}

/// The pointer of one frame, as the viewport reads it from the window's input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerInput {
    /// The buttons held now.
    pub held: ButtonSet,
    /// The buttons that went down this frame.
    pub pressed: ButtonSet,
    /// Whether a drag on the canvas is in progress.
    pub drag: Drag,
    /// The modifiers held now.
    pub mods: ModSet,
    /// Where the pointer is.
    pub at: ScreenPoint,
    /// How it moved this frame.
    pub moved: ScreenVec,
    /// The wheel this frame, in its units, positive away from the person.
    pub wheel: f64,
    /// Whether it is over the canvas.
    pub over: Over,
    /// Where the drag in progress began.
    pub began: Began,
    /// The time of the frame since the window opened.
    pub now: Duration,
}

/// Whether the gesture of `row` is made by `input`, beginning where the row asks.
fn made(row: NavRow, input: &PointerInput) -> bool {
    if row.gesture.mods != input.mods {
        return false;
    }
    let pressed = match row.gesture.press {
        Press::AnyButton => input.drag == Drag::OnCanvas && !input.held.is_empty(),
        Press::Buttons(buttons) => input.drag == Drag::OnCanvas && input.held == buttons,
        Press::NoButton => input.held.is_empty() && input.over == Over::Canvas && input.moved.length() > 0.0,
    };
    let begun = match row.start {
        Start::Anywhere => true,
        Start::EmptySpace => input.began == Began::OnEmpty,
        Start::OnModel => input.began == Began::OnModel,
    };
    pressed && begun
}

/// THE navigation of the 3D view this frame by the layout's table alone: the first row the pointer makes.
#[must_use]
pub fn nav_action(table: &NavTable, input: &PointerInput) -> Option<NavAction> {
    table.rows.iter().find(|row| made(**row, input)).map(|row| row.action)
}

/// Whether a row may move a sketch's sheet. The left button alone is the sketch's own there - it draws, grabs and,
/// with Ctrl or Shift, adds to the selection - so a gesture holding it moves the sheet only as a chord with the right
/// or the middle button. A gesture of any button moves the sheet with every button but the left one alone, which
/// [`sheet_action`] leaves to the sketch before the table is read: the program's own layout moves the sheet with
/// Shift and the right or the middle button, and draws the box with Shift and the left one (Reported behaviour: Shift
/// with a left drag drew the box and moved the sheet under it at once).
fn sheet_may_take(row: NavRow) -> bool {
    match row.gesture.press {
        Press::AnyButton | Press::NoButton => true,
        Press::Buttons(buttons) => !buttons.has(Button::Left) || buttons.len() >= 2,
    }
}

/// The rows of the layout's table that move a sketch's sheet: its moves and zooms that leave the left button alone to
/// the sketch.
fn table_sheet_rows(table: &NavTable) -> Vec<NavRow> {
    table
        .rows
        .iter()
        .copied()
        .filter(|row| matches!(row.action, NavAction::Pan | NavAction::Zoom))
        .filter(|row| sheet_may_take(*row))
        .collect()
}

/// THE GESTURES THAT MOVE A SKETCH'S SHEET under the layout of `table`, as [`sheet_action`] answers them: the moves
/// and zooms of the table that leave the left button to the sketch, and in the program's own layout the middle button
/// moving the sheet. For the help, which lists them beside the gestures of the 3D view.
#[must_use]
pub fn sheet_rows(table: &NavTable) -> Vec<NavRow> {
    let mut rows = table_sheet_rows(table);
    if table.layout == qymcad_settings::MouseNav::Qymcad {
        rows.push(NavRow {
            gesture: Gesture { press: Press::Buttons(ButtonSet::of(&[Button::Middle])), mods: ModSet::NONE },
            start: Start::Anywhere,
            action: NavAction::Pan,
        });
    }
    rows
}

/// The navigation of a sketch's sheet this frame: a flat sheet has nothing to turn, so only the moves and zooms of the
/// layout that leave the left button to the sketch; and in the program's own layout the middle button moves the sheet.
#[must_use]
pub fn sheet_action(table: &NavTable, input: &PointerInput) -> Option<NavAction> {
    let left_alone = input.held == ButtonSet::of(&[Button::Left]);
    let by_table = table_sheet_rows(table).into_iter().find(|row| made(*row, input)).map(|row| row.action);
    if left_alone {
        return None;
    }
    let own = table.layout == qymcad_settings::MouseNav::Qymcad
        && input.held.has(Button::Middle)
        && input.drag == Drag::OnCanvas;
    by_table.or(own.then_some(NavAction::Pan))
}

/// How much the pointer asks to zoom this frame, in wheel units: the wheel where the layout zooms with it, plus the
/// movement of a zoom gesture, one unit per point, up nearer (and right nearer under the pen's layout). Measured at two
/// units per point, a framed block's near corner went off the canvas on a 120-point movement; one unit per point scales
/// the view 1.27 times on it.
#[must_use]
pub fn zoom_steps(table: &NavTable, input: &PointerInput, gesture_zooms: GestureZoom) -> ZoomSteps {
    let wheel = match table.wheel {
        Wheel::Zooms => input.wheel,
        Wheel::Ignored => 0.0,
    };
    let sideways = match table.sideways {
        Sideways::Zooms => input.moved.x,
        Sideways::Ignored => 0.0,
    };
    let moved = match gesture_zooms {
        GestureZoom::Yes => -input.moved.y + sideways,
        GestureZoom::No => 0.0,
    };
    ZoomSteps { wheel: wheel + moved }
}

/// Whether a zoom gesture is made this frame, as [`GestureState::action`] answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GestureZoom {
    /// A zoom gesture is made.
    Yes,
    /// None.
    No,
}

/// The long press of the hold latch.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Hold {
    /// The left button is not held.
    #[default]
    Idle,
    /// Held since `since` at `at`, not yet long enough.
    Pressed { at: ScreenPoint, since: Duration },
    /// Moved before it was held long enough: an ordinary drag.
    Moved,
    /// Held long enough: the left button moves the view until it goes up.
    On,
}

/// The middle-click zoom latch.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum ZoomLatch {
    /// Off.
    #[default]
    Off,
    /// The middle button is held and a left or right press began at `since`.
    Clicking { since: Duration },
    /// On until the middle button goes up.
    On,
}

/// The navigation gesture in progress, owned by the view state and not by the window's memory.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct GestureState {
    /// The point a turn turns about, taken once when the turn began and held while it lasts: a point taken anew every
    /// frame would be under a moving pointer, and the view would swim.
    pub pivot: Option<Point3>,
    /// The model point grabbed where a pan began.
    pub grip: Option<Point3>,
    /// Where the frame of selection began.
    pub frame_from: Option<ScreenPoint>,
    hold: Hold,
    zoom: ZoomLatch,
}

impl GestureState {
    /// The navigation this frame, with the latches of the layout applied and updated; the pivot, the grip and the frame
    /// start are dropped when their gesture ends.
    pub fn action(&mut self, table: &NavTable, input: &PointerInput) -> Option<NavAction> {
        self.step_hold(table, input);
        self.step_zoom(table, input);
        let left_drag = input.held == ButtonSet::of(&[Button::Left]) && input.drag == Drag::OnCanvas;
        let action = if self.zoom == ZoomLatch::On {
            Some(NavAction::Zoom)
        } else if self.hold == Hold::On && left_drag {
            Some(NavAction::Pan)
        } else {
            nav_action(table, input)
        };
        if !matches!(action, Some(NavAction::Orbit | NavAction::Tilt)) {
            self.pivot = None;
        }
        if action != Some(NavAction::Pan) {
            self.grip = None;
        }
        if action != Some(NavAction::Frame) {
            self.frame_from = None;
        }
        action
    }

    /// The pivot of the turn in progress, taken by `take` when the turn begins.
    pub fn pivot_or(&mut self, take: impl FnOnce() -> Point3) -> Point3 {
        *self.pivot.get_or_insert_with(take)
    }

    /// The point grabbed by the pan in progress, taken by `take` when the pan begins.
    pub fn grip_or(&mut self, take: impl FnOnce() -> Point3) -> Point3 {
        *self.grip.get_or_insert_with(take)
    }

    fn step_hold(&mut self, table: &NavTable, input: &PointerInput) {
        if table.latch != Latch::HoldToPan || !input.held.has(Button::Left) {
            self.hold = Hold::Idle;
            return;
        }
        if input.pressed.has(Button::Left) {
            self.hold = Hold::Pressed { at: input.at, since: input.now };
            return;
        }
        if let Hold::Pressed { at, since } = self.hold {
            if input.at.distance(at) > HOLD_STILL {
                self.hold = Hold::Moved;
            } else if input.now.saturating_sub(since) >= HOLD_TIME {
                self.hold = Hold::On;
            }
        }
    }

    fn step_zoom(&mut self, table: &NavTable, input: &PointerInput) {
        if table.latch != Latch::MiddleClickZooms || !input.held.has(Button::Middle) {
            self.zoom = ZoomLatch::Off;
            return;
        }
        let side = |set: ButtonSet| set.has(Button::Left) || set.has(Button::Right);
        if side(input.pressed) {
            self.zoom = ZoomLatch::Clicking { since: input.now };
            return;
        }
        if let ZoomLatch::Clicking { since } = self.zoom
            && !side(input.held)
        {
            self.zoom = if input.now.saturating_sub(since) < LATCH_CLICK { ZoomLatch::On } else { ZoomLatch::Off };
        }
    }
}
