//! THE WINDOWS OF THE PROGRAM: the one door they are opened by, the window in front and the Esc it is owed.
//!
//! What the windows need remembered from one frame to the next lives in one record, `Watch`, an egui plugin: egui hands
//! it the input before each pass, while the layers are still the ones the person saw when pressing, and the code of the
//! frame reaches it by reference. Kept in the memory of the context instead, the sets were cloned out on every pass.

use super::draw::menus_id;
use std::collections::HashSet;

/// THE ROOM FOR WINDOWS: the screen below the menus, as the last frame laid them out. egui places a window with no
/// place of its own 16 points in from the corner of the rect it is held to, the whole screen by default - over the menu
/// bar, where the grab of its corner took the click meant for "File". A window held to this room opens below the bar
/// and is not dragged over it.
fn room_for_windows(ctx: &egui::Context) -> egui::Rect {
    let screen = ctx.content_rect();
    let below = menus_bottom(ctx).unwrap_or(screen.min.y).clamp(screen.min.y, screen.max.y);
    egui::Rect::from_min_max(egui::pos2(screen.min.x, below), screen.max)
}

/// The bottom of the menu bar, as the last frame laid it out.
fn menus_bottom(ctx: &egui::Context) -> Option<f32> {
    ctx.data(|d| d.get_temp::<f32>(menus_id()))
}

/// A WINDOW OF THE PROGRAM: the one way one is opened. `egui::Window::new` is refused by clippy everywhere but this
/// crate (`disallowed-methods` in the workspace `clippy.toml`), and anywhere but here by the sweep of
/// `qymcad/src/window_door_guard.rs`.
///
/// It gets an identity of its own: without one egui takes it from the title (`Id::new(title.text())`, egui 0.35
/// `containers/window.rs:103`) and keeps the place, size and folding of the window under it, in memory and on disk. A
/// title is translated, so the window was a different one in every language, placed anew when the language changed.
///
/// It is held to the room below the menus (`room_for_windows`), and written down as a window (`window_in_front`).
pub fn window<'open>(title: impl Into<egui::WidgetText>, id: egui::Id, ctx: &egui::Context) -> egui::Window<'open> {
    with(ctx, |w| w.windows.insert(id));
    egui::Window::new(title).id(id).constrain_to(room_for_windows(ctx))
}

/// WHO THE ESC OF THIS FRAME IS FOR. Asked once, at the top of the frame, before anything reads the keys.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EscFor {
    /// No Esc came, or the windows have no part in it: what reads the keys behind them takes it.
    TheWork,
    /// A menu, a context menu or a list stands open over the window in front: the key closes it, and goes no further.
    AMenu,
    /// A text field of a window held the keyboard and egui let it go on the press: that was all the press did.
    AFieldLetGo,
    /// A text field of a window still holds the keyboard after a bare Esc: it locked the key to itself, to close its list
    /// or cancel its edit, and the key is left in the frame for it alone.
    AFieldKeepsIt,
    /// A repeat the system sends while Esc is held down, after the windows took the press: the same press again.
    TheHeldPress,
    /// The windows in front of the person, the topmost first (`window_in_front` is the first): the key closes the first
    /// that closes, and a window already closed, or one that has no way to close, passes it to the one under it.
    Windows(Vec<egui::Id>),
}

/// WHO THE ESC OF THIS FRAME IS FOR.
///
/// A field being typed into takes it first. egui lets go of a plain field on a bare Esc as the pass begins
/// (`Focus::begin_pass`, egui 0.35 `memory/mod.rs:582`), so the field is the one `Watch` saw holding the keyboard before
/// the pass. A field of a window still holding it after a bare Esc locked the key to itself (`EscFor::AFieldKeepsIt`);
/// after an Esc with a modifier, which egui lets no field go on, the ladder of the work lets it go. Reported behaviour:
/// Esc in the filter of the keys let the field go and put the line in hand down; Esc in a field of the parameters was
/// taken away from it and did nothing; Ctrl+Esc in the search of the settings did nothing.
///
/// Held down, the key comes again every frame as repeats; the windows take the first press, and the repeats of a press
/// they took are theirs too. Reported behaviour: a held Esc closed every window, one a frame, and then put the line in
/// hand down.
pub fn esc_for(ctx: &egui::Context) -> EscFor {
    match esc_press(ctx) {
        EscPress::Absent => EscFor::TheWork,
        EscPress::Repeat if with(ctx, |w| w.hold == Hold::Windows) => EscFor::TheHeldPress,
        EscPress::Repeat => EscFor::TheWork,
        EscPress::Fresh => fresh_esc_for(ctx),
    }
}

/// Who a fresh press of Esc is for.
fn fresh_esc_for(ctx: &egui::Context) -> EscFor {
    match with(ctx, |w| w.field_held()) {
        Some(FieldHeld { stands: FieldIn::ASearch, .. }) => {}
        Some(f) if ctx.memory(|m| m.has_focus(f.id)) => return if matches!(f.stands, FieldIn::AWindow) && esc_bare(ctx) { EscFor::AFieldKeepsIt } else { EscFor::TheWork },
        Some(FieldHeld { stands: FieldIn::AWindow, .. }) => return EscFor::AFieldLetGo,
        Some(FieldHeld { stands: FieldIn::TheWork, .. }) => return EscFor::TheWork,
        None if ctx.egui_wants_keyboard_input() => return EscFor::TheWork,
        None => {}
    }
    match in_front(ctx) {
        InFront::AMenu => EscFor::AMenu,
        InFront::Windows(ids) if !ids.is_empty() => EscFor::Windows(ids),
        InFront::Windows(_) => EscFor::TheWork,
    }
}

/// WHETHER THE FRAME HOLDS AN ESC FOR THE LADDER OF THE WORK: one the windows left in the frame, and not one a field of
/// a window keeps for itself (`EscFor::AFieldKeepsIt`), which the field reads as it is drawn.
pub fn esc_for_the_work(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape)) && esc_for(ctx) != EscFor::AFieldKeepsIt
}

/// THE REPEATS OF THE ESC HELD DOWN ARE THE WINDOWS', though the press itself is left in the frame - for a field of a
/// window that keeps it. Reported behaviour: Esc held in a field of the parameters cancelled the edit, and its repeats
/// put the line in hand down.
pub fn hold_esc(ctx: &egui::Context) {
    with(ctx, |w| w.hold = Hold::Windows);
}

/// The text field that held the keyboard when the input of the pass came.
#[derive(Clone, Copy)]
struct HeldField {
    id: egui::Id,
    layer: egui::LayerId,
}

/// The text field that held the keyboard, and where it stands.
struct FieldHeld {
    id: egui::Id,
    stands: FieldIn,
}

/// Where the text field that held the keyboard stands.
enum FieldIn {
    /// A window: the field keeps the Esc.
    AWindow,
    /// A search (`esc_closes_from_its_field`): the field passes the Esc on to it.
    ASearch,
    /// Not in a window: the tree, the bar of a tool, a box at the geometry.
    TheWork,
}

/// How Esc came in the input of this frame.
enum EscPress {
    Absent,
    /// Pressed now.
    Fresh,
    /// Only the repeats of a press held down.
    Repeat,
}

/// Whether Esc came pressed with no modifier held.
fn esc_bare(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: true, modifiers, .. } if !modifiers.any())))
}

fn esc_press(ctx: &egui::Context) -> EscPress {
    ctx.input(|i| {
        let mut presses = i.events.iter().filter_map(|e| match e {
            egui::Event::Key { key: egui::Key::Escape, pressed: true, repeat, .. } => Some(*repeat),
            _ => None,
        });
        match presses.next() {
            None => EscPress::Absent,
            Some(first) if !first || presses.any(|repeat| !repeat) => EscPress::Fresh,
            Some(_) => EscPress::Repeat,
        }
    })
}

/// TAKE THE ESC OF THIS FRAME OFF IT for the windows: nothing read later in the frame sees it, nor the repeats of the
/// press while it is held - also when the press itself was taken already, by the table of keys waiting for one.
/// Answers whether the frame still held an Esc.
pub fn take_esc(ctx: &egui::Context) -> bool {
    let taken = ctx.input_mut(esc_taken_off);
    with(ctx, |w| w.hold = Hold::Windows);
    taken
}

/// ESC TAKEN OFF THE INPUT WHATEVER MODIFIER IS HELD, as `key_pressed` reads it. `consume_key(Modifiers::NONE, ..)` left
/// Ctrl+Esc and Cmd+Esc in the frame, and the readers behind take Esc by `key_pressed`, with any modifier. Reported
/// behaviour: Ctrl+Esc over the table of keys put the line in hand down and left the settings open.
pub fn esc_taken_off(i: &mut egui::InputState) -> bool {
    let before = i.events.len();
    i.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: true, .. }));
    i.events.len() < before
}

/// THE WINDOW IN FRONT: the topmost of the windows `window` opened that the last frame drew, standing on its own, not
/// folded to its title and not left behind by a press on the work - and none while a menu, a context menu or a list
/// stands open over it. Read from the layers of the frame before, the one the person saw when pressing.
///
/// A window on the windows' layer counts, and one on a layer above it that closes on Esc by a record of its own (the
/// question of unsaved changes stands over its backdrop that way); the notice of a crash, put over every window, is
/// neither a window in front nor a menu. A menu counts only over the window in front: the backdrop of a question,
/// under the question, is none.
///
/// A window is known by being written down where it is opened, not by being on the windows' layer: a box of fields at
/// the geometry, the words of a tool and a bar over the view share that layer and are raised on it as they appear, and
/// counted as windows they took Esc from the settings by which of the two had appeared last. A window closed keeps its
/// place at the top of the order until another is raised; only the drawn ones count.
///
/// A window folded or left behind stands aside, and the one under it is in front. Reported behaviour: with Help folded
/// above the settings, Esc went past both to the line in hand.
pub fn window_in_front(ctx: &egui::Context) -> Option<egui::Id> {
    match in_front(ctx) {
        InFront::Windows(ids) => ids.first().copied(),
        InFront::AMenu => None,
    }
}

/// What stands in front of the person (`window_in_front`).
enum InFront {
    /// The windows in front, the topmost first; none when nothing stands over the work.
    Windows(Vec<egui::Id>),
    AMenu,
}

/// What a layer drawn the last frame is to the Esc.
enum Standing {
    Window(egui::Id),
    AMenu,
}

fn in_front(ctx: &egui::Context) -> InFront {
    // A MENU IS A POPUP egui KEEPS OPEN: a layer over the windows with no popup open is a barrier or a card laid over
    // everything - of a loud rebuild, of a file being written - and no menu. Counted as one, it swallowed every Esc for
    // as long as it stood.
    let popup = egui::Popup::is_any_open(ctx);
    let drawn: Vec<Standing> = with(ctx, |w| {
        ctx.memory(|m| {
            let areas = m.areas();
            m.layer_ids()
                .filter(|l| areas.is_visible(l))
                .filter_map(|l| {
                    if !w.windows.contains(&l.id) {
                        (popup && l.order == egui::Order::Foreground).then_some(Standing::AMenu)
                    } else if l.order == egui::Order::Middle || w.closes_on_esc.contains(&l.id) {
                        Some(Standing::Window(l.id))
                    } else {
                        None
                    }
                })
                .collect()
        })
    });
    let mut windows = Vec::new();
    for s in drawn.into_iter().rev() {
        match s {
            Standing::AMenu if windows.is_empty() => return InFront::AMenu,
            Standing::AMenu => {}
            Standing::Window(id) if !folded(id, ctx) && holds_the_attention(id, ctx) => windows.push(id),
            Standing::Window(_) => {}
        }
    }
    InFront::Windows(windows)
}

/// Whether the window `id` is folded to its title. egui 0.35 keeps the folding of a window under its id
/// `.with("collapsing")` (`containers/window.rs:640`).
fn folded(id: egui::Id, ctx: &egui::Context) -> bool {
    egui::collapsing_header::CollapsingState::load(ctx, id.with("collapsing")).is_some_and(|s| !s.is_open())
}

/// WHETHER THE WINDOW `id` HOLDS THE PERSON'S ATTENTION: no press landed on the work - the view, a panel, a box at the
/// geometry - since it came up or was last pressed in. A window kept open beside the view while modelling is left
/// behind by the first press on the view, and Esc goes to the tool, the drag or the pick in hand, as with no window
/// open; a press inside a window gives that window its Esc back, and no other. A menu, the menu bar or a list pressed changes
/// nothing. Reported behaviour: with Help or the parameters parked beside the view, every Esc meant for the work closed
/// them.
fn holds_the_attention(id: egui::Id, ctx: &egui::Context) -> bool {
    with(ctx, |w| !w.left_behind.contains(&id))
}

/// THE WINDOW `id` IS NEVER LEFT BEHIND by a press on the work: it stands over the middle of the view or asks a question,
/// rather than standing beside the view while the person works there. Called each frame it is drawn. Reported
/// behaviour: on a blank document, a click on the empty view and Esc left the start screen open.
pub fn never_left_behind(id: egui::Id, ctx: &egui::Context) {
    with(ctx, |w| w.before_the_work.insert(id));
}

/// THE WINDOW `id` IS A SEARCH: its field is the window, and Esc in it closes the window rather than letting the field
/// go. It stands over the work for a word to be typed, so a press on the view never leaves it behind. Called each frame
/// it is drawn. Reported behaviour: Esc in the field of the command search left the search open; after a click on the
/// view Esc left it open too.
pub fn esc_closes_from_its_field(id: egui::Id, ctx: &egui::Context) {
    with(ctx, |w| w.searches.insert(id));
}

/// A WINDOW THAT CLOSES ON ESC BY A RECORD OF ITS OWN, not one of the program's list of windows: called each frame it
/// is drawn, it is written down as such, and answers whether the Esc of this frame was handed to it (`give_esc`). The
/// window reads no Esc itself: the door at the top of the frame decides which window is in front and takes the key off
/// the frame, so the tool in hand behind never sees it. Read by the window itself, the key closed the window and put
/// the tool down as well.
pub fn esc_closes(id: egui::Id, ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    with(ctx, |w| {
        w.closes_on_esc.insert(id);
        w.esc_owed.is_some_and(|owed| owed.to == id && owed.pass == pass)
    })
}

/// HAND THE ESC OF THIS FRAME TO THE WINDOW `id`, if it closes on Esc by a record of its own (`esc_closes`); answers
/// whether it does. The window, drawn later in the frame, closes itself.
pub fn give_esc(id: egui::Id, ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    with(ctx, |w| {
        let closes = w.closes_on_esc.contains(&id);
        if closes {
            w.esc_owed = Some(EscOwed { to: id, pass });
        }
        closes
    })
}

/// The Esc handed to a window, in the pass it was pressed in: a window not drawn in that pass does not take it later.
#[derive(Clone, Copy)]
struct EscOwed {
    to: egui::Id,
    pass: u64,
}

/// Who holds the Esc held down.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Hold {
    /// Not held, or held for the work.
    #[default]
    Free,
    /// The windows took the press; its repeats are theirs.
    Windows,
}

/// WHAT THE WINDOWS NEED REMEMBERED from one frame to the next. Every set holds ids of windows, which are each window's
/// own, so none grows with the frames.
#[derive(Default)]
struct Watch {
    /// The windows opened by `window`.
    windows: HashSet<egui::Id>,
    /// The windows that close on Esc by a record of their own (`esc_closes`).
    closes_on_esc: HashSet<egui::Id>,
    esc_owed: Option<EscOwed>,
    /// The windows never left behind (`never_left_behind`).
    before_the_work: HashSet<egui::Id>,
    /// The windows whose field passes Esc on to them (`esc_closes_from_its_field`).
    searches: HashSet<egui::Id>,
    /// The text field that held the keyboard when the input of this pass came, before egui read it.
    field: Option<HeldField>,
    /// The windows shown when a press landed on the work, still shown since.
    left_behind: HashSet<egui::Id>,
    hold: Hold,
    /// Esc was let go in the input of the last pass.
    released: bool,
}

impl egui::plugin::Plugin for Watch {
    fn debug_name(&self) -> &'static str {
        "the windows and the Esc they are owed"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.field = if ctx.text_edit_focused() { ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).map(|r| HeldField { id: r.id, layer: r.layer_id }) } else { None };
        // THE HOLD ENDS THE PASS AFTER THE RELEASE: a slow frame brings the last repeat with the release, and that repeat
        // is still the held press. A fresh press starts a hold anew.
        if std::mem::take(&mut self.released) {
            self.hold = Hold::Free;
        }
        for e in &input.events {
            match e {
                egui::Event::Key { key: egui::Key::Escape, pressed: true, repeat: false, .. } => self.hold = Hold::Free,
                egui::Event::Key { key: egui::Key::Escape, pressed: false, .. } => self.released = true,
                _ => {}
            }
        }
        // a window closed and opened again comes up in front of the person anew
        if !self.left_behind.is_empty() {
            ctx.memory(|m| self.left_behind.retain(|id| m.areas().is_visible(&egui::LayerId::new(egui::Order::Middle, *id))));
        }
        let menus = menus_bottom(ctx);
        let presses = input.events.iter().filter_map(|e| match e {
            egui::Event::PointerButton { pos, pressed: true, .. } => Some(*pos),
            _ => None,
        });
        for pos in presses {
            match ctx.layer_id_at(pos) {
                Some(l) if self.windows.contains(&l.id) => {
                    self.left_behind.remove(&l.id);
                }
                Some(l) if !matches!(l.order, egui::Order::Background | egui::Order::Middle) => {}
                // the menu bar is the way to the windows, not the work
                _ if menus.is_some_and(|bottom| pos.y < bottom) => {}
                _ => self.left_behind = self.beside_the_work(ctx),
            }
        }
    }
}

impl Watch {
    /// The text field that held the keyboard and where it stands; `None` when no field held it.
    fn field_held(&self) -> Option<FieldHeld> {
        let f = self.field?;
        let stands = if !self.windows.contains(&f.layer.id) {
            FieldIn::TheWork
        } else if self.searches.contains(&f.layer.id) {
            FieldIn::ASearch
        } else {
            FieldIn::AWindow
        };
        Some(FieldHeld { id: f.id, stands })
    }

    /// The windows shown now that a press on the work leaves behind.
    fn beside_the_work(&self, ctx: &egui::Context) -> HashSet<egui::Id> {
        ctx.memory(|m| {
            m.layer_ids()
                .filter(|l| l.order == egui::Order::Middle && self.windows.contains(&l.id) && !self.before_the_work.contains(&l.id) && !self.searches.contains(&l.id) && m.areas().is_visible(l))
                .map(|l| l.id)
                .collect()
        })
    }
}

/// The record of the windows, put in at its first use. Never called from inside a closure of the context: the record
/// is locked first and the context after, the order egui keeps when it hands the record the input.
fn with<R>(ctx: &egui::Context, f: impl FnOnce(&mut Watch) -> R) -> R {
    f(&mut ctx.plugin_or_default::<Watch>().lock())
}
