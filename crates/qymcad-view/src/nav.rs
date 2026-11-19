//! THE table of mouse layouts: for each layout, which gesture does what to the view. The one job owned here: the data
//! of every layout, read from the program each layout copies rather than invented, as one table instead of a branch
//! per layout.
//!
//! A person choosing a layout named after a program wants that program's bindings; a layout that only resembles them
//! is worse than none. The program's own layout is the only place gestures of its own live.

use qymcad_settings::MouseNav;

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    /// The left (primary) button.
    Left,
    /// The right (secondary) button.
    Right,
    /// The middle button or the wheel pressed.
    Middle,
}

/// A keyboard modifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Modifier {
    /// Shift.
    Shift,
    /// Ctrl, or Command on a Mac.
    Ctrl,
    /// Alt, or Option on a Mac.
    Alt,
}

/// A set of buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct ButtonSet {
    bits: u8,
}

/// A set of modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct ModSet {
    bits: u8,
}

const fn button_bit(button: Button) -> u8 {
    match button {
        Button::Left => 1,
        Button::Right => 2,
        Button::Middle => 4,
    }
}

const fn modifier_bit(modifier: Modifier) -> u8 {
    match modifier {
        Modifier::Shift => 1,
        Modifier::Ctrl => 2,
        Modifier::Alt => 4,
    }
}

impl ButtonSet {
    /// No button.
    pub const NONE: ButtonSet = ButtonSet { bits: 0 };

    /// The set of `buttons`.
    #[must_use]
    pub const fn of(buttons: &[Button]) -> ButtonSet {
        let mut bits = 0;
        let mut index = 0;
        while index < buttons.len() {
            bits |= button_bit(buttons[index]);
            index += 1;
        }
        ButtonSet { bits }
    }

    /// Whether `button` is in the set.
    #[must_use]
    pub const fn has(self, button: Button) -> bool {
        self.bits & button_bit(button) != 0
    }

    /// Whether the set is empty.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.bits == 0
    }

    /// How many buttons.
    #[must_use]
    pub const fn len(self) -> u32 {
        self.bits.count_ones()
    }
}

impl ModSet {
    /// No modifier.
    pub const NONE: ModSet = ModSet { bits: 0 };

    /// The set of `modifiers`.
    #[must_use]
    pub const fn of(modifiers: &[Modifier]) -> ModSet {
        let mut bits = 0;
        let mut index = 0;
        while index < modifiers.len() {
            bits |= modifier_bit(modifiers[index]);
            index += 1;
        }
        ModSet { bits }
    }

    /// Whether `modifier` is in the set.
    #[must_use]
    pub const fn has(self, modifier: Modifier) -> bool {
        self.bits & modifier_bit(modifier) != 0
    }
}

/// What has to be pressed for a gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    /// A drag by whichever button: the program's own layout turns with any of them.
    AnyButton,
    /// A drag holding exactly these buttons, no other.
    Buttons(ButtonSet),
    /// A movement with no button at all: a touchpad moves the view on a modifier and a movement.
    NoButton,
}

/// A gesture: what is pressed and which modifiers are held, matched exactly, so a layout whose pan is Shift and
/// whose turn is bare never pans and turns at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Gesture {
    /// What is pressed.
    pub press: Press,
    /// The modifiers held, exactly.
    pub mods: ModSet,
}

/// What a gesture does to the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavAction {
    /// Turn the eye about the centre or the pivot.
    Orbit,
    /// Move the view sideways.
    Pan,
    /// Zoom by the movement, up nearer.
    Zoom,
    /// Tilt the picture about the line of sight.
    Tilt,
    /// Take a part and carry it, without its gizmo.
    TakePart,
    /// Draw the frame of selection.
    Frame,
}

/// Where a drag must begin for a row to apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Start {
    /// Anywhere.
    Anywhere,
    /// On empty space only.
    EmptySpace,
    /// On the model only.
    OnModel,
}

/// One row of a layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NavRow {
    /// The gesture.
    pub gesture: Gesture,
    /// Where it must begin.
    pub start: Start,
    /// What it does.
    pub action: NavAction,
}

/// Whether the wheel zooms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wheel {
    /// It zooms.
    Zooms,
    /// It does nothing to the view: the touchpad has no wheel and zooms by a gesture.
    Ignored,
}

/// Whether a movement sideways zooms too, beside up and down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sideways {
    /// Right nearer, left farther: the pen's layout.
    Zooms,
    /// Only up and down zoom.
    Ignored,
}

/// What a short click of the middle button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MiddleClick {
    /// Looks at the point under it: it comes to the middle of the view and the view turns about it.
    LooksAtPoint,
    /// Nothing.
    Nothing,
}

/// Whether a bare click in the 3D view takes what is under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BareClick {
    /// It takes it.
    Takes,
    /// Only a click with Ctrl or Shift takes: the bare left button turns the model.
    NeedsModifier,
}

/// A press that changes what a gesture does while it lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Latch {
    /// None.
    None,
    /// The left button held still (6 points) for 0.63 s moves the view instead of turning it until it goes up: the
    /// program's hold, 0.9 of the system's 0.7 s.
    HoldToPan,
    /// The middle button held and a short click (under 0.5 s) of the left or right one: moving zooms until the middle
    /// button goes up.
    MiddleClickZooms,
}

/// The table of one layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavTable {
    /// The layout.
    pub layout: MouseNav,
    /// Its gestures, the first matching row deciding.
    pub rows: Vec<NavRow>,
    /// Whether the wheel zooms.
    pub wheel: Wheel,
    /// Whether a sideways movement zooms.
    pub sideways: Sideways,
    /// What the middle click does.
    pub middle_click: MiddleClick,
    /// What a bare click does.
    pub bare_click: BareClick,
    /// The latch of the layout.
    pub latch: Latch,
}

const LEFT: Button = Button::Left;
const RIGHT: Button = Button::Right;
const MIDDLE: Button = Button::Middle;
const SHIFT: Modifier = Modifier::Shift;
const CTRL: Modifier = Modifier::Ctrl;
const ALT: Modifier = Modifier::Alt;

/// A row: `buttons` held (empty: no button), `mods` exactly, beginning anywhere.
const fn row(buttons: &[Button], mods: &[Modifier], action: NavAction) -> NavRow {
    let press = if buttons.is_empty() { Press::NoButton } else { Press::Buttons(ButtonSet::of(buttons)) };
    NavRow { gesture: Gesture { press, mods: ModSet::of(mods) }, start: Start::Anywhere, action }
}

/// The same row, beginning only where `start` says.
const fn from(start: Start, row: NavRow) -> NavRow {
    NavRow { start, ..row }
}

/// A row of a drag by any button.
const fn any(mods: &[Modifier], action: NavAction) -> NavRow {
    NavRow { gesture: Gesture { press: Press::AnyButton, mods: ModSet::of(mods) }, start: Start::Anywhere, action }
}

/// THE table of `layout`. The rows are ordered so the first match decides: taking a part and the frame (which depend
/// on where the drag began) before the movements of the view.
#[must_use]
#[expect(clippy::too_many_lines, reason = "one row list per layout: the table reads whole")]
pub fn nav_table(layout: MouseNav) -> NavTable {
    use NavAction::{Frame, Orbit, Pan, TakePart, Tilt, Zoom};
    let rows = match layout {
        MouseNav::Qymcad => vec![
            from(Start::OnModel, row(&[LEFT], &[SHIFT], TakePart)),
            from(Start::EmptySpace, row(&[LEFT], &[], Frame)),
            any(&[], Orbit),
            any(&[SHIFT], Pan),
        ],
        MouseNav::Cad => vec![
            row(&[LEFT], &[], Frame),
            row(&[MIDDLE, LEFT], &[], Orbit),
            row(&[MIDDLE, RIGHT], &[], Orbit),
            row(&[RIGHT], &[SHIFT], Orbit),
            row(&[MIDDLE], &[], Pan),
            row(&[RIGHT], &[CTRL], Pan),
            row(&[RIGHT], &[CTRL, SHIFT], Zoom),
        ],
        MouseNav::Blender => vec![
            row(&[LEFT], &[], Frame),
            row(&[MIDDLE], &[], Orbit),
            row(&[MIDDLE], &[SHIFT], Pan),
            row(&[LEFT, RIGHT], &[], Pan),
            row(&[MIDDLE], &[CTRL], Zoom),
            row(&[RIGHT], &[CTRL, SHIFT], Zoom),
        ],
        MouseNav::Revit => vec![
            row(&[LEFT], &[], Frame),
            row(&[MIDDLE], &[SHIFT], Orbit),
            row(&[MIDDLE], &[], Pan),
            row(&[LEFT, RIGHT], &[], Pan),
            row(&[MIDDLE], &[CTRL], Zoom),
            row(&[RIGHT], &[CTRL, SHIFT], Zoom),
        ],
        MouseNav::Gesture => vec![
            row(&[LEFT], &[SHIFT], Frame),
            row(&[LEFT, RIGHT], &[], Tilt),
            row(&[LEFT], &[], Orbit),
            row(&[RIGHT], &[], Pan),
        ],
        MouseNav::Maya => vec![
            row(&[LEFT], &[SHIFT], Frame),
            row(&[LEFT], &[ALT], Orbit),
            row(&[MIDDLE], &[ALT], Pan),
            row(&[RIGHT], &[ALT], Zoom),
        ],
        MouseNav::Opencascade => vec![
            row(&[LEFT], &[], Frame),
            row(&[RIGHT], &[CTRL], Orbit),
            row(&[MIDDLE], &[], Pan),
            row(&[MIDDLE], &[CTRL], Pan),
            row(&[LEFT], &[CTRL], Zoom),
        ],
        MouseNav::Openinventor => vec![
            row(&[LEFT], &[], Orbit),
            row(&[MIDDLE], &[], Pan),
            row(&[LEFT], &[CTRL, SHIFT], Pan),
            row(&[], &[CTRL, SHIFT], Pan),
            row(&[LEFT, MIDDLE], &[], Zoom),
            row(&[MIDDLE], &[CTRL], Zoom),
            row(&[RIGHT], &[CTRL, SHIFT], Zoom),
        ],
        MouseNav::Openscad => vec![
            row(&[LEFT], &[], Orbit),
            row(&[RIGHT], &[], Pan),
            row(&[MIDDLE], &[], Zoom),
            row(&[RIGHT], &[SHIFT], Zoom),
            row(&[MIDDLE], &[SHIFT], Zoom),
        ],
        MouseNav::Tinkercad => vec![row(&[LEFT], &[], Frame), row(&[RIGHT], &[], Orbit), row(&[MIDDLE], &[], Pan)],
        MouseNav::Touchpad => vec![
            row(&[LEFT], &[], Frame),
            row(&[], &[ALT], Orbit),
            row(&[], &[SHIFT], Pan),
            row(&[], &[CTRL, SHIFT], Zoom),
        ],
        MouseNav::Den => vec![
            row(&[LEFT], &[SHIFT], Frame),
            row(&[LEFT], &[], Orbit),
            row(&[MIDDLE], &[], Pan),
            row(&[MIDDLE, LEFT], &[], Zoom),
        ],
    };
    NavTable {
        layout,
        rows,
        wheel: if layout == MouseNav::Touchpad { Wheel::Ignored } else { Wheel::Zooms },
        sideways: if layout == MouseNav::Den { Sideways::Zooms } else { Sideways::Ignored },
        middle_click: match layout {
            MouseNav::Cad
            | MouseNav::Blender
            | MouseNav::Revit
            | MouseNav::Openinventor
            | MouseNav::Maya
            | MouseNav::Gesture => MiddleClick::LooksAtPoint,
            MouseNav::Qymcad
            | MouseNav::Opencascade
            | MouseNav::Openscad
            | MouseNav::Tinkercad
            | MouseNav::Touchpad
            | MouseNav::Den => MiddleClick::Nothing,
        },
        bare_click: if layout == MouseNav::Openinventor { BareClick::NeedsModifier } else { BareClick::Takes },
        latch: match layout {
            MouseNav::Gesture => Latch::HoldToPan,
            MouseNav::Cad => Latch::MiddleClickZooms,
            MouseNav::Qymcad
            | MouseNav::Blender
            | MouseNav::Maya
            | MouseNav::Opencascade
            | MouseNav::Openinventor
            | MouseNav::Openscad
            | MouseNav::Revit
            | MouseNav::Tinkercad
            | MouseNav::Touchpad
            | MouseNav::Den => Latch::None,
        },
    }
}
