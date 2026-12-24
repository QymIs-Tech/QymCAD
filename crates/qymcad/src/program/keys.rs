//! THE KEYS OF A FRAME, as the settings name them: a key the toolkit reports pressed made a [`Chord`] of the settings'
//! own spelling, and a chord made the request of the action it is bound to - a general action of the program (undo,
//! save, copy, leave what is open) or a command of the workbench worked in, through the registry's catalogue.
//!
//! Alt is no modifier of a binding: held, it lets a bare binding through a field being typed into, as the settings'
//! one rule of a press says ([`chord_of`]).

use qymcad_home::Platform;
use qymcad_ops::ClipHow;
use qymcad_select::{SelectionChange, SelectionOp};
use qymcad_session::{ContextChange, FileRequest, SketchScopeChange};
use qymcad_settings::hotkeys::{AltKey, AreaId, Chord, Focus, KeyPress, PlatformKeys, Press, chord_of, general_rows};
use qymcad_tool::{Origin, UndoAtBox};

use super::{Program, World};
use crate::ask::{Ask, ChooseFor, CommandAsk, DeleteAsk, FileAsk, HistoryMove, Opening, RenameAsk};

/// THE REQUESTS OF THE KEYS PRESSED in this frame, the keyboard where `focus` says ([`focus_of_frame`]). A key the
/// tool in hand takes (Esc, Enter) is the tool frame's and is not read here while a tool is in hand.
pub(crate) fn asks_of_keys(ctx: &egui::Context, program: &Program, focus: Focus) -> Vec<Ask> {
    let presses: Vec<Press> = ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| {
                let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = event else {
                    return None;
                };
                let chord = qymcad_ui::pressed_chord(qymcad_ui::Pressed { key: *key, modifiers: *modifiers })?;
                let alt = if modifiers.alt { AltKey::Held } else { AltKey::Free };
                if field_keeps(&chord, focus, program) {
                    return None;
                }
                let focus = focus_of(*key, &chord, focus, program);
                Some(Press { chord, focus, alt })
            })
            .collect()
    });
    let keys = PlatformKeys::of(Platform::current());
    let mut asks: Vec<Ask> =
        presses.iter().filter_map(|press| chord_of(press, keys)).filter_map(|chord| ask_of(chord, program)).collect();
    asks.extend(clipboard_asks(ctx, focus, program));
    asks
}

/// THE COPY, THE CUT AND THE PASTE THE TOOLKIT REPORTS as events of their own: Ctrl+C, Ctrl+X and Ctrl+V reach a
/// frame as `Event::Copy`, `Event::Cut` and `Event::Paste`, with no key, so a binding of them never matched and only
/// the menu copied (reported behaviour: Ctrl+C and Ctrl+V did nothing anywhere). A field being typed into keeps them
/// for its text.
fn clipboard_asks(ctx: &egui::Context, focus: Focus, program: &Program) -> Vec<Ask> {
    if focus == Focus::Field {
        return Vec::new();
    }
    let actions: Vec<GeneralAction> = ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::Copy => Some(GeneralAction::Copy),
                egui::Event::Cut => Some(GeneralAction::Cut),
                egui::Event::Paste(_) => Some(GeneralAction::Paste),
                egui::Event::Text(_)
                | egui::Event::Key { .. }
                | egui::Event::PointerMoved(_)
                | egui::Event::MouseMoved(_)
                | egui::Event::PointerButton { .. }
                | egui::Event::PointerGone
                | egui::Event::Zoom(_)
                | egui::Event::Rotate(_)
                | egui::Event::Ime(_)
                | egui::Event::Touch { .. }
                | egui::Event::MouseWheel { .. }
                | egui::Event::WindowFocused(_)
                | egui::Event::AccessKitActionRequest(_)
                | egui::Event::Screenshot { .. } => None,
            })
            .collect()
    });
    if actions.iter().any(|a| matches!(a, GeneralAction::Copy | GeneralAction::Cut)) {
        mark_clipboard(ctx);
    }
    actions.into_iter().filter_map(|action| action.ask(program)).collect()
}

/// What a copy of the program puts into the clipboard of the system, so the toolkit reports the Ctrl+V after it.
const CLIP_MARK: &str = "qymcad-clip";

/// THE MARK OF A COPY IN THE CLIPBOARD OF THE SYSTEM: the toolkit reports Ctrl+V only while that clipboard holds text,
/// so every copy and cut of the program, by its keys, the Edit menu or the menu of the view, puts the mark there, as
/// the released window did, and the paste after it is reported whatever the clipboard held before.
pub(crate) fn mark_clipboard(ctx: &egui::Context) {
    ctx.copy_text(CLIP_MARK.to_owned());
}

/// Where the keyboard is this frame: in a field being typed into, or free.
pub(crate) fn focus_now(ctx: &egui::Context) -> Focus {
    if ctx.egui_wants_keyboard_input() { Focus::Field } else { Focus::Free }
}

/// WHERE THE KEYS OF THIS FRAME ARE MEANT, the keyboard where `last` says it stood as the frame before ended: an Esc
/// pressed in a field is the field's (it gives the typing back), though the toolkit lets the field's keyboard go on Esc
/// as the frame begins, before the keys are read. The door for the keys; a key held ([`held`]) reads [`focus_now`].
pub(crate) fn focus_of_frame(ctx: &egui::Context, last: Focus) -> Focus {
    let esc_of_a_field = last == Focus::Field && ctx.input(|input| input.key_pressed(egui::Key::Escape));
    if esc_of_a_field { Focus::Field } else { focus_now(ctx) }
}

/// Where a press of `key` stands while the keyboard is where `focus` says: a field keeps its presses, but for those
/// meant past it - F1, which types nothing, and Undo while the box of a tool that takes it stands
/// ([`qymcad_tool::ToolView::undo_at_box`]: the shape is in the document already and the key is meant for it, as the
/// released sketch took it). A chord with Ctrl the field does not keep (the search of the commands by Ctrl+K, which
/// the released window ran from a field) reaches its binding by the settings' rule of a press ([`chord_of`]).
fn focus_of(key: egui::Key, chord: &Chord, focus: Focus, program: &Program) -> Focus {
    let at_box = program.hand.tools.undo_at_box();
    let undo_past = at_box != UndoAtBox::Past && general_of(chord, program) == Some(GeneralAction::Undo);
    if key == egui::Key::F1 || undo_past { Focus::Free } else { focus }
}

/// Whether a press of `chord` where the keyboard is `focus` belongs to the field holding it whatever is held: the
/// second keys of the delete and of the search, Backspace and Space, are the field's own, Alt or not (Alt+Backspace
/// deletes a word on a Mac), as the released window read them only with no field holding the keyboard.
fn field_keeps(chord: &Chord, focus: Focus, program: &Program) -> bool {
    focus == Focus::Field
        && matches!(general_of(chord, program), Some(GeneralAction::DeleteBack | GeneralAction::SearchSpace))
}

/// The general action `chord` is bound to in the settings; none for a chord of no general row.
fn general_of(chord: &Chord, program: &Program) -> Option<GeneralAction> {
    let keys = &program.world.store.settings().hotkeys;
    let press = KeyPress { area: &AreaId::general(), chord, keys: PlatformKeys::of(Platform::current()) };
    let action = keys.action_for(&general_rows(), press)?;
    GeneralAction::of(action.action.as_str())
}

/// The request a chord is bound to: a general action first, then a command of the workbench worked in.
fn ask_of(chord: &Chord, program: &Program) -> Option<Ask> {
    // every code of the general rows is a general action, so a chord of a general row never reaches a command
    if let Some(general) = general_of(chord, program) {
        return general.ask(program);
    }
    let world = &program.world;
    let keys = &world.store.settings().hotkeys;
    let bench = world.active_bench()?;
    let press = KeyPress { area: bench.area(), chord, keys: PlatformKeys::of(Platform::current()) };
    let command = world.registry.commands().for_chord(keys, press)?;
    Some(Ask::Command(CommandAsk { command: command.clone(), origin: Origin::Key }))
}

/// A GENERAL ACTION OF THE PROGRAM: every code of the settings' general rows, each answered by the program. The rows
/// are the settings' table; this is what the program does with each, exhaustively, so the reference of the keys lists
/// exactly what a key does here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GeneralAction {
    /// Esc: the tool in hand goes back a stage (its frame takes the key); with nothing in hand the selection goes.
    Cancel,
    /// Enter: the tool in hand applies (its frame takes the key); with nothing in hand there is nothing to apply.
    Apply,
    /// Delete: what is selected is deleted, asked first.
    Delete,
    /// Delete by its second key, Backspace.
    DeleteBack,
    /// F2: the selected row of the tree is renamed in place.
    Rename,
    /// Leave what is open: the sketch, then the component stepped into.
    ExitContext,
    /// Undo the last step.
    Undo,
    /// Redo the step undone last.
    Redo,
    /// Redo by its second key.
    RedoShift,
    /// Save the document.
    Save,
    /// Save the document under another file.
    SaveAs,
    /// Copy what is selected.
    Copy,
    /// Cut what is selected.
    Cut,
    /// Paste what the clipboard holds.
    Paste,
    /// Select everything of what is open.
    SelectAll,
    /// Give the keyboard to the search of the commands; pressed again from the search, take it back.
    Search,
    /// The search by its second key, Space, while the keyboard is free.
    SearchSpace,
    /// F1: the help on what is in hand.
    Help,
    /// Held: the near faces seen through while a tool waits for a face.
    SeeThrough,
    /// "Select other": the face behind under the pointer.
    SelectOtherBehind,
    /// "Select other": the face before under the pointer.
    SelectOtherBefore,
}

impl GeneralAction {
    /// Every general action, in the order of the settings' rows.
    pub(crate) const ALL: [GeneralAction; 21] = [
        GeneralAction::Cancel,
        GeneralAction::Apply,
        GeneralAction::Delete,
        GeneralAction::DeleteBack,
        GeneralAction::Rename,
        GeneralAction::ExitContext,
        GeneralAction::Undo,
        GeneralAction::Redo,
        GeneralAction::RedoShift,
        GeneralAction::Save,
        GeneralAction::SaveAs,
        GeneralAction::Copy,
        GeneralAction::Cut,
        GeneralAction::Paste,
        GeneralAction::SelectAll,
        GeneralAction::Search,
        GeneralAction::SearchSpace,
        GeneralAction::Help,
        GeneralAction::SeeThrough,
        GeneralAction::SelectOtherBehind,
        GeneralAction::SelectOtherBefore,
    ];

    /// The code the settings' general row of this action carries.
    pub(crate) const fn code(self) -> &'static str {
        match self {
            GeneralAction::Cancel => "cancel",
            GeneralAction::Apply => "apply",
            GeneralAction::Delete => "delete",
            GeneralAction::DeleteBack => "delete-back",
            GeneralAction::Rename => "rename",
            GeneralAction::ExitContext => "exit-context",
            GeneralAction::Undo => "undo",
            GeneralAction::Redo => "redo",
            GeneralAction::RedoShift => "redo-shift",
            GeneralAction::Save => "save",
            GeneralAction::SaveAs => "save-as",
            GeneralAction::Copy => "copy",
            GeneralAction::Cut => "cut",
            GeneralAction::Paste => "paste",
            GeneralAction::SelectAll => "select-all",
            GeneralAction::Search => "search",
            GeneralAction::SearchSpace => "search-space",
            GeneralAction::Help => "help",
            GeneralAction::SeeThrough => "see-through",
            GeneralAction::SelectOtherBehind => "select-other-behind",
            GeneralAction::SelectOtherBefore => "select-other-before",
        }
    }

    /// The action of the general row coded `code`; none for a code the program does not answer.
    pub(crate) fn of(code: &str) -> Option<GeneralAction> {
        GeneralAction::ALL.into_iter().find(|action| action.code() == code)
    }

    /// The request the action makes now. Esc and Enter belong to the tool in hand while one is held (its frame reads
    /// them); with nothing in hand Esc lets the selection go and Enter has nothing to apply.
    pub(crate) fn ask(self, program: &Program) -> Option<Ask> {
        let world = &program.world;
        let in_hand = program.hand.tools.held().is_some();
        match self {
            // the window of the scale asked again takes its own Esc
            GeneralAction::Cancel if program.hand.rescaling.is_some() => None,
            // a drawing waiting for its plane is let go by Esc
            GeneralAction::Cancel if !in_hand && crate::panels::seat::waits(program) => {
                Some(Ask::Landing(qymcad_session::PendingAnswer::Drop))
            }
            // a work plane waiting for its face gives it up, nothing changed, and says so
            GeneralAction::Cancel if !in_hand && crate::panels::plane_face::waiting(program).is_some() => {
                Some(Ask::PlaneFace(crate::ask::PlaneFaceAsk::GiveUp))
            }
            // a request of a workbench waiting for a copy is let go by Esc, as by Undo
            GeneralAction::Cancel if !in_hand && program.copying_waits() => Some(Ask::History(HistoryMove::Undo)),
            // a new sketch with nothing drawn and nothing picked is left by Esc, and so taken back: it was opened by
            // mistake
            GeneralAction::Cancel if !in_hand && nothing_in_the_sketch(world) => Some(leave(world)),
            GeneralAction::Cancel => {
                (!in_hand).then(|| Ask::Select(SelectionChange::of(SelectionOp::Clear, Vec::new())))
            }
            // the key of seeing through is held, not pressed: the view reads it every frame
            GeneralAction::Apply | GeneralAction::SeeThrough => None,
            GeneralAction::SelectOtherBehind => Some(Ask::SelectOther(qymcad_viewport::OtherStep::Behind)),
            GeneralAction::SelectOtherBefore => Some(Ask::SelectOther(qymcad_viewport::OtherStep::Before)),
            GeneralAction::Delete | GeneralAction::DeleteBack => Some(Ask::Delete(DeleteAsk::Ask)),
            GeneralAction::Rename => Some(Ask::Rename(RenameAsk::Start)),
            // a tool whose bar stands with Apply applies by Enter, so Ctrl+Enter does not leave the context under it
            // (released: only with no Part command and no pattern of the sketch armed)
            GeneralAction::ExitContext if applies_by_enter(program) => None,
            GeneralAction::ExitContext => Some(leave(world)),
            // with the scale of an import asked again, Undo leaves it as it was, as the released window took Ctrl+Z
            GeneralAction::Undo if program.hand.rescaling.is_some() => {
                Some(Ask::Rescale(crate::ask::RescaleAsk::Leave))
            }
            // a file waiting for its units is no step yet: Undo lets it go, as the released Ctrl+Z dropped the import
            GeneralAction::Undo if world.session.read().pending().is_some() => {
                Some(Ask::Landing(qymcad_session::PendingAnswer::Drop))
            }
            GeneralAction::Undo => Some(Ask::History(HistoryMove::Undo)),
            GeneralAction::Redo | GeneralAction::RedoShift => Some(Ask::History(HistoryMove::Redo)),
            GeneralAction::Save => Some(Ask::File(FileAsk::Request(FileRequest::Save))),
            GeneralAction::SaveAs => Some(Ask::File(FileAsk::Choose(ChooseFor::SaveAs))),
            GeneralAction::Copy => Program::clip_ask(world, ClipHow::Copy, Origin::Key),
            GeneralAction::Cut => Program::clip_ask(world, ClipHow::Move, Origin::Key),
            GeneralAction::Paste => Some(Ask::Paste),
            GeneralAction::SelectAll => Some(Ask::SelectAll),
            GeneralAction::Search | GeneralAction::SearchSpace => Some(Ask::FocusSearch),
            GeneralAction::Help => Some(Ask::Open(Opening::Article(article_in_hand(program)?))),
        }
    }
}

/// THE ARTICLE F1 OPENS: the one of the tool in hand, else the overview of the workbench worked in, else the first
/// page. F1 answers about what the person is busy with; the contents are the answer "go and look for it yourself".
fn article_in_hand(program: &Program) -> Option<qymcad_help::ArticleId> {
    let world = &program.world;
    if let Some(tool) = program.hand.tools.held()
        && let qymcad_tool::ArticleRef::Builtin(article) = &tool.spec.head.help
    {
        return Some(article.clone());
    }
    let section = world
        .active_bench()
        .and_then(|bench| world.registry.benches().find(|owned| owned.id() == bench).map(|owned| owned.head().help));
    section
        .and_then(|section| qymcad_help::ArticleId::new(&format!("{}/index", section.as_str())))
        .or_else(|| qymcad_help::ArticleId::new(crate::panels::help::FRONT))
}

/// THE KEY OF A GENERAL ACTION as this system writes it: the binding the person gave it, else its factory one; empty
/// when it has none. A menu item shows it beside its words, so a key rebound in the settings is the key the menu names.
pub(crate) fn general_key(program: &Program, action: GeneralAction) -> String {
    let world = &program.world;
    let rows = general_rows();
    rows.iter()
        .find(|row| row.action.action.as_str() == action.code())
        .map(|row| world.words.key_label(&world.store.settings().hotkeys.binding(&rows, &row.action).portable()))
        .unwrap_or_default()
}

/// WHETHER THE KEY OF A GENERAL ACTION IS HELD now: the one chord the person bound it to, else its factory one, down
/// with its modifiers, while no field holds the keyboard; a sequence or no key is never held.
pub(crate) fn held(ctx: &egui::Context, program: &Program, action: GeneralAction) -> qymcad_tool::KeyHeld {
    // a key typed into a field is a letter of what is typed, not a key held: "w" in a name left the bodies see-through
    if focus_now(ctx) == Focus::Field {
        return qymcad_tool::KeyHeld::Free;
    }
    let rows = general_rows();
    let binding = rows
        .iter()
        .find(|row| row.action.action.as_str() == action.code())
        .map(|row| program.world.store.settings().hotkeys.binding(&rows, &row.action));
    let down = binding.is_some_and(|binding| match binding.chords() {
        [chord] => {
            let press = qymcad_ui::press_of(chord);
            ctx.input(|input| input.key_down(press.key) && input.modifiers.matches_logically(press.modifiers))
        }
        _ => false,
    });
    if down { qymcad_tool::KeyHeld::Held } else { qymcad_tool::KeyHeld::Free }
}

/// THE KEYS OF THE BUTTONS OF A TOOL as the person presses them now ([`qymcad_ui::PressTips`]): the binding of the row
/// that presses the button ([`qymcad_tool::Commands::presser`]), the one the person gave it, else its factory one.
/// While a field holds the keyboard a binding is reached only after Alt ([`chord_of`]), so the hint names "Alt+U"
/// then, as the released hint did (`hotkey_hint`). A sequence of chords is named whole, as stored.
pub(crate) struct PressKeys<'a> {
    /// The world: the registry's rows and the person's bindings.
    pub(crate) world: &'a World,
    /// Where the keyboard is this frame.
    pub(crate) focus: Focus,
}

impl qymcad_ui::PressTips for PressKeys<'_> {
    fn key_of(&self, tool: &qymcad_tool::ToolId, press: &qymcad_tool::PressKey) -> Option<String> {
        let world = self.world;
        let row = world.registry.commands().presser(tool, press)?;
        let binding = world.store.settings().hotkeys.binding(&crate::help_tables::every_key_row(world), &row.action);
        let pressed = match binding.chords() {
            [] => return None,
            [chord] => match self.focus {
                Focus::Field => format!("Alt+{}", chord.portable()),
                Focus::Free => chord.portable(),
            },
            [_, _, ..] => binding.portable(),
        };
        Some(world.words.key_label(&pressed))
    }
}

/// Whether the bar of the tool in hand stands with Apply now: a command of the Part, a pattern of the sketch, a tool
/// of the sketch while its box stands. Its Enter applies what it holds.
fn applies_by_enter(program: &Program) -> bool {
    program.hand.tools.held().is_some_and(|held| held.ends() == qymcad_tool::Ends::ApplyCancel)
}

/// Leave what is open: the sketch first, then the component stepped into.
pub(crate) fn leave(world: &World) -> Ask {
    if world.sketch().is_some() { Ask::Sketch(SketchScopeChange::Leave) } else { Ask::Navigate(ContextChange::Leave) }
}

/// Whether a sketch is open as it was made ([`qymcad_session::SessionView::sketch_as_made`]) and nothing is picked: the
/// sketch the session takes back on leaving.
fn nothing_in_the_sketch(world: &World) -> bool {
    let read = world.session.read();
    read.selection().is_empty() && world.sketch().is_some_and(|sketch| read.sketch_as_made(sketch))
}

/// THE SWITCH OF THE TOOL IN HAND A MODE OF THE WORKBENCH SETS AS WELL, the other way of [`workbench_mode`]: the tool
/// in hand of the mode's workbench declares a switch of the mode's key, lit otherwise than the mode is set now - the
/// line taken, then "Construction" pressed, builds construction. `None` for no such switch. Reported behaviour: with a
/// tool in hand and no point laid, the construction button changed colour and the tool built the old kind.
pub(crate) fn tool_switch(program: &Program, set: &crate::ask::SwitchAsk) -> Option<qymcad_tool::SwitchIs> {
    let held = program.hand.tools.held()?;
    // a mode of the bar at rest the tool shares, as workbench_mode reads it the other way
    let rest = program.world.registry.rest_switches(&set.switch.bench).any(|spec| spec.key == set.switch.key);
    let ours = rest && held.spec.id.bench == set.switch.bench && held.spec.switch(&set.switch.key).is_some();
    (ours && held.state.lit(&set.switch.key) != set.lit)
        .then(|| qymcad_tool::SwitchIs { key: set.switch.key.clone(), is: set.lit })
}

/// The mode of the workbench a switch of the tool in hand sets as well: a switch of the tool sharing its key with a
/// switch the workbench holds on the bar with nothing in hand ([`qymcad_tool::SwitchShown::RestBar`]), at the state
/// the tool holds it, as the released "Constr." of a drawing tool and of the bar at rest were one flag. `None` for a
/// key of no such switch, or with nothing in hand.
pub(crate) fn workbench_mode(program: &Program, key: &qymcad_tool::SwitchKey) -> Option<crate::ask::SwitchAsk> {
    let held = program.hand.tools.held()?;
    let bench = held.spec.id.bench.clone();
    let declared = program.world.registry.rest_switches(&bench).any(|spec| spec.key == *key);
    declared.then(|| crate::ask::SwitchAsk {
        switch: qymcad_tool::PathSwitchRef { bench, key: key.clone() },
        lit: held.state.lit(key),
    })
}
