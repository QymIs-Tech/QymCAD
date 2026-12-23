//! THE FRAME OF THE TOOL IN HAND, drawn from the host's read side ([`ToolView`]): the bar of options ([`draw_bar`]),
//! the box of fields at the geometry ([`draw_box`]), the plate of words in the lower corner of the view
//! ([`draw_plate`]) and the keys of the frame ([`tool_keys`]). The handles are the view's: it lays them once as the
//! value its one picker hits and its painter draws, and a drag of one comes to the host as the view's drag; the box
//! is told where they stand ([`HandleOnScreen`]) and stands clear of them.
//!
//! Every drawing answers what the person did as [`ToolEvent`]s; none changes the host. The caller hands the events to
//! `ToolHost::step` and draws the next frame from the view the host answers. What the drawing keeps between frames -
//! the state of each field, where the box stands - is a [`ToolFrameState`] the caller owns, never a record in the
//! toolkit's memory.
//!
//! One look for every tool: a mode group is a drop-down list, a switch is a tick box, a press is a
//! button, a slot reads what it holds or what it asks for, and the bar ends with Apply and Cancel laid from the right,
//! Apply outermost and shut by the gate with the gate's words on hover.

mod at_geometry;
mod bar;
mod boxed;
mod kept;
mod keys;
mod place;
mod plate;
mod rows;
mod track;
mod words;

use crate::glyph_words;
use std::collections::BTreeMap;

use egui::{Button, Id, Pos2, Rect, RichText, Stroke, Ui, Vec2};
use egui_phosphor::regular as ph;
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_scheme::{Palette, Role};
use qymcad_tool::{Ends, FieldKey, Gate, IconRef, PressKey, ToolEvent, ToolId, ToolSpec};
use qymcad_words::Words;

use crate::field::FieldState;
use crate::icon::ButtonIcon;
use crate::look::role_colour;

pub use bar::{BarLook, RestChip, Tally, draw_bar, draw_rest_bar};
pub use boxed::{BoxLook, FIELD_WIDTH, draw_box};
pub use keys::tool_keys;
pub use place::{
    BoxPlacing, CLEARANCE, FIRST_SIZE, HandleOnScreen, Laid, Laying, Side, SlotSpot, Spot, place_box, shape_spot,
    stood_by,
};
pub use plate::{PlateLook, draw_plate, plate_words};

/// The icons of the tools as the icon themes resolved them: the frame draws the head of a tool with its icon. The
/// caller resolves a built-in icon through the cascade of themes and a plugin icon through the plugin's own files.
pub trait ToolIcons {
    /// The icon of a theme or of a plugin for `icon`, `None` when it resolves to nothing.
    fn themed(&self, icon: &IconRef) -> Option<ButtonIcon<'_>>;

    /// The icon to draw for `icon`, `None` when it resolves to nothing (the head is then its name alone): a glyph of
    /// the font of icons as it is, an icon of a theme or of a plugin as the themes resolve it.
    fn icon(&self, icon: &IconRef) -> Option<ButtonIcon<'_>> {
        match icon {
            IconRef::Glyph(glyph) => Some(ButtonIcon::Glyph(crate::glyph_of(*glyph))),
            IconRef::Builtin(_) | IconRef::Plugin(_) => self.themed(icon),
        }
    }
}

/// The keys that press the buttons of a tool, as the person presses them now: the caller knows the bindings and
/// where the keyboard is. The hint of a button names its key, as the released bar named "U" or "Alt+U"
/// (`hotkey_hint`).
pub trait PressTips {
    /// The key that presses the button `press` of the tool `tool` now, written the platform's way: a bare key from
    /// the view, the same key after Alt while a field holds the keyboard; `None` for a button no key presses.
    fn key_of(&self, tool: &ToolId, press: &PressKey) -> Option<String>;
}

/// Keys that press no button: a frame drawn without bindings (a check, a picture of the bar alone).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPressTips;

impl PressTips for NoPressTips {
    fn key_of(&self, _tool: &ToolId, _press: &PressKey) -> Option<String> {
        None
    }
}

/// Icons that resolve to nothing: a frame drawn without themes (a check, a picture of the bar alone).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoToolIcons;

impl ToolIcons for NoToolIcons {
    fn themed(&self, _icon: &IconRef) -> Option<ButtonIcon<'_>> {
        None
    }
}

/// What the frame keeps between frames for the tool in hand, owned by the caller beside the host. Taken anew when the
/// tool in hand changes, so a field of one tool never keeps what was typed into the field of another.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolFrameState {
    id: Id,
    tool: Option<ToolId>,
    fields: BTreeMap<FieldKey, FieldState>,
    stood: Option<place::Stood>,
    /// Where a person moved each box at a place of the geometry, by the name of its place.
    moved: BTreeMap<String, Pos2>,
    /// Where the plate of the tool stood on the frame before, when it said anything: the boxes keep off it.
    plate: Option<Rect>,
    /// Where the person clicked last in the view since the tool was taken: the boxes keep it in sight.
    clicked: Option<Pos2>,
}

impl ToolFrameState {
    /// The state of a frame with nothing drawn yet. `id` names the frame; its box and fields are told apart
    /// under it.
    #[must_use]
    pub fn new(id: Id) -> ToolFrameState {
        ToolFrameState {
            id,
            tool: None,
            fields: BTreeMap::new(),
            stood: None,
            moved: BTreeMap::new(),
            plate: None,
            clicked: None,
        }
    }

    /// The state of a field of the box, as the field widget keeps it.
    #[must_use]
    pub fn field(&self, field: &FieldKey) -> Option<&FieldState> {
        self.fields.get(field)
    }

    /// Where a person moved the box, when they did since the tool was taken.
    #[must_use]
    pub fn moved_to(&self) -> Option<Pos2> {
        self.stood.and_then(|stood| stood.moved)
    }

    /// THE POINT A ZOOM HOLDS STILL while the box of the tool in hand was drawn in the frame `frame` or the one before:
    /// what the box stands by, or for an arrow its foot, a box moved by hand aside. `None` once
    /// the box is not drawn.
    #[must_use]
    pub fn box_spot(&self, frame: u64) -> Option<Pos2> {
        self.stood.filter(|stood| stood.frame + 1 >= frame).map(|stood| stood.hold)
    }

    /// Forgets the tool once nothing is in hand: the same tool taken again starts its fields and its box anew, as a
    /// tool taken for the first time does; where a person moved a box and the place clicked last stay. Reported
    /// behaviour: a dimension whose take was put down by Esc in its value field kept that field's state, and at its
    /// next take the Cancel of the bar left it in hand.
    pub fn let_go(&mut self) {
        if self.tool.is_some() {
            let moved = std::mem::take(&mut self.moved);
            *self = ToolFrameState { moved, clicked: self.clicked, ..ToolFrameState::new(self.id) };
        }
    }

    /// Follows the tool in hand: a tool other than the one the state was kept for starts the state anew.
    fn follow(&mut self, spec: &ToolSpec) {
        if self.tool.as_ref() != Some(&spec.id) {
            *self =
                ToolFrameState { tool: Some(spec.id.clone()), clicked: self.clicked, ..ToolFrameState::new(self.id) };
        }
    }

    /// HEARS A CLICK IN THE VIEW laid in `view`, a click on a box or a window over it aside: the place the person
    /// clicked last, kept through a tool taken and put down and forgotten once the view moves, is what a box keeps in
    /// sight - the field it brings does not cover the place just clicked, the pick that took the tool's selection
    /// included. Called every frame, a tool in hand or not.
    ///
    /// Reported behaviour: the box of a contour lay over the place clicked, in a view narrowed by the panels.
    pub fn hear_click(&mut self, ctx: &egui::Context, view: Rect) {
        // a click, not the end of a drag: a frame of selection or a handle pulled leaves no place picked
        let clicked = ctx.input(|input| input.pointer.primary_clicked().then(|| input.pointer.interact_pos()));
        if let Some(at) = clicked.flatten().filter(|at| crate::view_seen_at(ctx, view, *at)) {
            self.clicked = Some(at);
        }
        // the view turned, slid or zoomed: the place on the screen no longer stands where the person clicked
        let moved = ctx.input(|input| input.pointer.is_decidedly_dragging() || input.smooth_scroll_delta != Vec2::ZERO);
        if moved {
            self.clicked = None;
        }
    }

    /// The place the person clicked last in the view, as [`ToolFrameState::hear_click`] heard it.
    fn clicked(&self) -> Option<Pos2> {
        self.clicked
    }

    /// The id of the widget of field `field`.
    fn field_id(&self, field: &FieldKey) -> Id {
        self.id.with(("field", field.as_str()))
    }
}

/// The words of a value being checked: said while the check of a trial runs, before Enter is pressed.
///
/// Reported behaviour: the trial of a fillet ran for minutes, Apply grey, and the words that it checks came only with
/// Enter.
pub(crate) fn checking_notice() -> Notice {
    Notice { tone: Tone::Info, phrase: Phrase::new(key!("cmd-trial-checking")) }
}

/// What the gate says while it stands: the words of what is missing, of the refusal, of the check running.
pub(crate) fn gate_words(gate: &Gate) -> Option<Notice> {
    match gate {
        Gate::Waiting(notice) => Some(notice.clone()),
        Gate::Refused(refusal) => Some(Notice::of(refusal)),
        Gate::Checking => Some(checking_notice()),
        Gate::Open | Gate::Applying => None,
    }
}

/// Whether Apply goes through the gate: Apply waits for the check and for a trial build of the value, never for a
/// light preview (a light preview being worked out is [`Gate::Open`]).
pub(crate) fn gate_opens(gate: &Gate) -> bool {
    match gate {
        Gate::Open => true,
        Gate::Waiting(_) | Gate::Refused(_) | Gate::Checking | Gate::Applying => false,
    }
}

/// What draws the ends of a bar or a box.
pub(crate) struct EndsLook<'a> {
    pub(crate) ends: Ends,
    pub(crate) gate: &'a Gate,
    pub(crate) words: &'a Words,
    pub(crate) palette: &'a Palette,
}

/// The buttons a tool ends with, laid from the right: Apply outermost and Cancel beside it - or the one button that
/// puts the tool down. Apply is always green and always pressed as Enter is: a gate that is shut answers the press in
/// the words Enter is answered with, and says them under the pointer before it is pressed. Each button does what its
/// key does: a button that answers a click with nothing says the way out is here, and it is not.
///
/// Reported behaviour: Apply of a box at a shape stood grey while nothing was typed, though Enter there closes the box
/// and leaves the shape free; a grey button reads as "not now", and the person looked for what was missing.
pub(crate) fn draw_ends(ui: &mut Ui, look: &EndsLook<'_>) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    match look.ends {
        Ends::ApplyCancel => {
            let confirm = role_colour(look.palette, Role::Confirm);
            let words = glyph_words(ph::CHECK, &look.words.say_key(key!("cmd-apply-enter")));
            let apply = Button::new(RichText::new(words).color(confirm).strong()).stroke(Stroke::new(1.0, confirm));
            let mut apply = ui.add(apply);
            if !gate_opens(look.gate)
                && let Some(why) = gate_words(look.gate)
            {
                apply = apply.on_hover_text(look.words.say(&why.phrase));
            }
            if apply.clicked() {
                events.push(ToolEvent::ApplyButton);
            }
            if refuse_button(ui, look, key!("cmd-cancel-esc")) {
                events.push(ToolEvent::CancelButton);
            }
        }
        // a tool that only closes is put down with a plain button: nothing is dropped by it; a bar ending by its box
        // reaches here resolved ([`qymcad_tool::ToolView::ends`]), and with no box it closes
        Ends::Close | Ends::ByBox => {
            let words = glyph_words(ph::X, &look.words.say_key(key!("cmd-close-esc")));
            if ui.button(words).clicked() {
                events.push(ToolEvent::CloseButton);
            }
        }
        Ends::Nothing => {}
    }
    events
}

/// The button a tool is put down with, in the colour the scheme gives it.
fn refuse_button(ui: &mut Ui, look: &EndsLook<'_>, word: qymcad_phrase::Key) -> bool {
    let refuse = role_colour(look.palette, Role::Refuse);
    let words = glyph_words(ph::X, &look.words.say_key(word));
    ui.add(Button::new(RichText::new(words).color(refuse)).stroke(Stroke::new(1.0, refuse))).clicked()
}
