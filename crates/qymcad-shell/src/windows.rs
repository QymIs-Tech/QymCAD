//! THE WINDOWS OF THE PROGRAM: the one door they are opened by, the window in front and the Esc it is owed.

use super::draw::menus_id;

/// THE ROOM FOR WINDOWS: the screen below the menus, as the last frame laid them out. egui places a window with no
/// place of its own 16 points in from the corner of the rect it is held to, the whole screen by default - over the menu
/// bar, where the grab of its corner took the click meant for "File". A window held to this room opens below the bar
/// and is not dragged over it.
fn room_for_windows(ctx: &egui::Context) -> egui::Rect {
    let screen = ctx.content_rect();
    let below = ctx.data(|d| d.get_temp::<f32>(menus_id())).unwrap_or(screen.min.y).clamp(screen.min.y, screen.max.y);
    egui::Rect::from_min_max(egui::pos2(screen.min.x, below), screen.max)
}

/// A WINDOW OF THE PROGRAM: the one way one is opened. `egui::Window::new` is refused by clippy everywhere but this
/// crate (`disallowed-methods` in the workspace `clippy.toml`), and anywhere but here by the sweep of
/// `qymcad/src/window_door_guard.rs`.
///
/// It gets an identity of its own: without one egui takes it from the title (`Id::new(title.text())`, egui 0.35
/// `containers/window.rs:103`) and keeps the place, size and folding of the window under it, in memory and on disk. A
/// title is translated, so the window was a different one in every language, placed anew when the language changed.
///
/// It is held to the room below the menus (`room_for_windows`), and written down as a window (`front_window`).
pub fn window<'open>(title: impl Into<egui::WidgetText>, id: egui::Id, ctx: &egui::Context) -> egui::Window<'open> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Windows>(windows_id()).0.insert(id));
    watch_the_input(ctx);
    egui::Window::new(title).id(id).constrain_to(room_for_windows(ctx))
}

/// THE WINDOW IN FRONT: the topmost of the windows `window` opened that the last frame drew, standing on its own.
///
/// A window is known by being written down where it is opened, not by being on the windows' layer: a box of fields at
/// the geometry, the words of a tool and a bar over the view share that layer and are raised on it as they appear, and
/// counted as windows they took Esc from the settings by which of the two had appeared last. A window closed keeps its
/// place at the top of the order until another is raised; only the drawn ones count.
pub fn front_window(ctx: &egui::Context) -> Option<egui::Id> {
    let windows = ctx.data(|d| d.get_temp::<Windows>(windows_id())).unwrap_or_default();
    ctx.memory(|m| {
        let areas = m.areas();
        m.layer_ids().filter(|l| l.order == egui::Order::Middle && windows.0.contains(&l.id) && areas.is_visible(l) && areas.parent_layer(*l).is_none()).last().map(|l| l.id)
    })
}

/// WHETHER A MENU, A CONTEXT MENU OR A LIST STANDS OPEN OVER THE WINDOWS, as the last frame drew them: a layer over the
/// windows that is not itself a window `window` opened. The notice of a crash is put over every window and is no menu;
/// counted as one, it held Esc and the keys of the table from every window while it stood.
pub fn menu_over_windows(ctx: &egui::Context) -> bool {
    let windows = ctx.data(|d| d.get_temp::<Windows>(windows_id())).unwrap_or_default();
    ctx.memory(|m| m.areas().visible_layer_ids().iter().any(|l| l.order == egui::Order::Foreground && !windows.0.contains(&l.id)))
}

/// WHETHER A TEXT FIELD HELD THE KEYBOARD WHEN THE INPUT OF THIS PASS CAME, before egui read that input. egui lets go
/// of a plain field on a bare Esc as the pass begins (`Focus::begin_pass`, egui 0.35 `memory/mod.rs:582`), so asked
/// after that, a field being typed into looked like no field at all and its Esc closed the window around it.
pub fn a_field_held_the_keyboard(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Watched>(watched_id())).is_some_and(|w| w.field_held)
}

/// WHETHER THE WINDOW `id` HOLDS THE PERSON'S ATTENTION: no press landed on the work - the view, a panel, a box at the
/// geometry - since it came up or was last pressed in. A window kept open beside the view while modelling is left
/// behind by the first press on the view, and Esc goes to the tool, the drag or the pick in hand, as with no window
/// open; a press inside the window gives the windows their Esc back. A menu or a list pressed changes nothing.
/// Reported behaviour: with Help or the parameters parked beside the view, every Esc meant for the work closed them.
pub fn holds_the_attention(id: egui::Id, ctx: &egui::Context) -> bool {
    !ctx.data(|d| d.get_temp::<Watched>(watched_id())).is_some_and(|w| w.left_behind.contains(&id))
}

/// What `InputWatch` wrote down before the pass took its input.
#[derive(Clone, Default)]
struct Watched {
    field_held: bool,
    /// The windows shown when a press landed on the work, still shown since.
    left_behind: std::collections::HashSet<egui::Id>,
}

/// Writes down, before each pass takes its input - while the layers are still the ones the person saw when pressing -
/// whether a text field had the keyboard and which windows a press on the work left behind. Put in by `window`, so it
/// watches from the pass after the first window is drawn.
struct InputWatch;

impl egui::plugin::Plugin for InputWatch {
    fn debug_name(&self) -> &'static str {
        "the keyboard and the presses the windows are owed"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let field_held = ctx.text_edit_focused();
        let windows = ctx.data(|d| d.get_temp::<Windows>(windows_id())).unwrap_or_default();
        let shown: std::collections::HashSet<egui::Id> =
            ctx.memory(|m| m.areas().visible_layer_ids().iter().filter(|l| l.order == egui::Order::Middle && windows.0.contains(&l.id)).map(|l| l.id).collect());
        let mut left_behind = ctx.data(|d| d.get_temp::<Watched>(watched_id())).unwrap_or_default().left_behind;
        // a window closed and opened again comes up in front of the person anew
        left_behind.retain(|id| shown.contains(id));
        let presses = input.events.iter().filter_map(|e| match e {
            egui::Event::PointerButton { pos, pressed: true, .. } => Some(*pos),
            _ => None,
        });
        for pos in presses {
            match ctx.layer_id_at(pos) {
                Some(l) if windows.0.contains(&l.id) => left_behind.clear(),
                Some(l) if !matches!(l.order, egui::Order::Background | egui::Order::Middle) => {}
                _ => left_behind.clone_from(&shown),
            }
        }
        ctx.data_mut(|d| d.insert_temp(watched_id(), Watched { field_held, left_behind }));
    }
}

/// The plugin put in once: egui keeps one plugin of a type and drops the second, but builds it before it looks.
fn watch_the_input(ctx: &egui::Context) {
    if ctx.data(|d| d.get_temp::<Watched>(watched_id())).is_none() {
        ctx.add_plugin(InputWatch);
    }
}

fn watched_id() -> egui::Id {
    egui::Id::new("what the input watch wrote down before the pass")
}

/// A WINDOW THAT CLOSES ON ESC BY A RECORD OF ITS OWN, not one of the program's list of windows: called each frame it
/// is drawn, it is written down as such, and answers whether the Esc of this frame was handed to it (`give_esc`). The
/// window reads no Esc itself: the door at the top of the frame decides which window is in front and takes the key off
/// the frame, so the tool in hand behind never sees it. Read by the window itself, the key closed the window and put
/// the tool down as well.
pub fn esc_closes(id: egui::Id, ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<ClosedOnEsc>(closed_on_esc_id()).0.insert(id);
        d.get_temp::<EscOwed>(esc_owed_id()).is_some_and(|owed| owed.to == id && owed.pass == pass)
    })
}

/// HAND THE ESC OF THIS FRAME TO THE WINDOW `id`, if it closes on Esc by a record of its own (`esc_closes`); answers
/// whether it does. The window, drawn later in the frame, closes itself.
pub fn give_esc(id: egui::Id, ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    let closes = ctx.data(|d| d.get_temp::<ClosedOnEsc>(closed_on_esc_id())).is_some_and(|w| w.0.contains(&id));
    if closes {
        ctx.data_mut(|d| d.insert_temp(esc_owed_id(), EscOwed { to: id, pass }));
    }
    closes
}

/// The windows that close on Esc by a record of their own.
#[derive(Clone, Default)]
struct ClosedOnEsc(std::collections::HashSet<egui::Id>);

/// The Esc handed to a window, in the pass it was pressed in: a window not drawn in that pass does not take it later.
#[derive(Clone, Copy)]
struct EscOwed {
    to: egui::Id,
    pass: u64,
}

fn closed_on_esc_id() -> egui::Id {
    egui::Id::new("the windows that close on Esc by a record of their own")
}

fn esc_owed_id() -> egui::Id {
    egui::Id::new("the window the Esc of this frame is handed to")
}

/// The windows opened by `window`. Their ids are each window's own, so the record does not grow with the frames.
#[derive(Clone, Default)]
struct Windows(std::collections::HashSet<egui::Id>);

fn windows_id() -> egui::Id {
    egui::Id::new("the windows of the program")
}
