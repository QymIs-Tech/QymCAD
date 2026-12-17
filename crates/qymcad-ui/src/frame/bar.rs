//! THE BAR OF THE TOOL IN HAND: its head (icon and name), its options as the spec declares them - the mode groups that
//! lead, the switches, the other mode groups, each a drop-down list, the presses, the slots with what they hold and
//! their reset - and the ends, Apply and Cancel, laid first from the right. A number never stands in the bar: every
//! field of a tool is drawn at the geometry ([`super::draw_box`]).

use crate::glyph_words;
use egui::{Align, Button, ComboBox, Layout, RichText, Ui};
use egui_phosphor::regular as ph;
use qymcad_notice::Notice;
use qymcad_phrase::MessageKey;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_scheme::{Palette, Role};
use qymcad_tool::{
    BoxOption, ChoiceKey, Flow, IconRef, InputRef, ItemDoes, ItemEvent, Lit, ModeGroup, ModeIs, Need, OptionOf,
    PressFace, PressSpec, Reset, RestBar, SlotKey, SlotSpec, Stage, SwitchIs, SwitchSpec, ToolEvent, ToolView, Wanted,
};
use qymcad_tool::{GroupPlace, SwitchLook};
use qymcad_words::Words;

use super::{EndsLook, PressTips, ToolIcons, draw_ends};
use crate::found::{FieldWidth, FoundName, FoundRow, Kept, SearchField, kept_rows};
use crate::icon::{ButtonIcon, ButtonState, ButtonTip, IconButton, Shape, icon_button, icon_widget, worded_button};
use crate::list_rows::glyph_of;
use crate::look::role_colour;
use crate::voice::tone_mark;

/// The most choices a group of the row holds; a group of more names what the tool makes and stands first, by the head.
const LEADS_PAST: usize = 6;
/// The size of the icon of the head of a tool, in points: the height of a line of body text and a little more.
const HEAD_ICON: f32 = 18.0;

/// What the bar is drawn with.
#[derive(Clone, Copy)]
pub struct BarLook<'a> {
    /// The words of the person's language.
    pub words: &'a Words,
    /// The colours of the scheme.
    pub palette: &'a Palette,
    /// The icons of the tools.
    pub icons: &'a dyn ToolIcons,
    /// The count the bar tells beside its ends.
    pub tally: Tally,
    /// The keys that press its buttons now.
    pub tips: &'a dyn PressTips,
}

/// The count a bar tells at its end, beside Apply and Cancel: how many things are selected, where the workbench worked
/// in says its bars tell it (every tool of the Sketch did), or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tally {
    /// Nothing is told.
    Nothing,
    /// The count of the things selected.
    Selected(u32),
}

/// Draws the bar of the tool in hand into the row `ui` is bounded by, and answers what the person did on it.
pub fn draw_bar(ui: &mut Ui, view: &ToolView<'_>, look: &BarLook<'_>) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    // the ends first, outermost from the right, then everything else in what is left of the row, wrapping there: no
    // option stands under Apply and Cancel. Reported behaviour: with the choices of a chamfer as lists the bar ran to
    // the right edge, and "Flip an edge" stood under Cancel, which took its click.
    // a row first, its layouts held to its top: the first row stands where it stood whatever the ends are (Close, or
    // the taller outlined Apply and Cancel) and however many rows the rest wraps into. Reported behaviour: centred on
    // the height of the row, the head of the bar moved when Apply and Cancel came up after the first pick.
    let _row = ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            events.extend(bar_ends(ui, view, look));
            let _rest = ui.with_layout(Layout::left_to_right(Align::Min).with_main_wrap(true), |ui| {
                events.extend(bar_body(ui, view, look, BarRows::InRow));
            });
        });
    });
    events
}

/// THE BODY OF THE BAR OF THE TOOL IN HAND - its head, its options, its slots and what the tool reads - laid as `rows`
/// asks, without the ends: the command bar lays it in its row, the ends beside it; the popup of the tool, where the
/// settings put the options there, lays each item on a line of its own over its fields.
pub(super) fn bar_body(ui: &mut Ui, view: &ToolView<'_>, look: &BarLook<'_>, rows: BarRows) -> Vec<ToolEvent> {
    match rows {
        BarRows::InRow => head(ui, view, look),
        BarRows::OneALine => {
            let _head = ui.horizontal(|ui| head(ui, view, look));
        }
    }
    let options = OptionLook {
        words: look.words,
        palette: look.palette,
        tips: look.tips,
        caption: GroupCaption::Said,
        among: Among::Bar,
    };
    let mut events = bar_options(ui, view, &options, rows);
    events.extend(bar_slots(ui, view, look, rows));
    // what the tool reads of the document or found, of no option, after the slots
    for said in &view.derived.bar_says {
        item(ui, rows, |ui| weak_words(ui, look.words.say(said)));
    }
    if let Some(track) = &view.derived.track {
        events.extend(item(ui, rows, |ui| super::track::draw_track(ui, track, look.words, look.palette)));
    }
    events
}

/// How the body of the bar lays its items.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum BarRows {
    /// One after another in a row that wraps, a separator between them: the command bar.
    InRow,
    /// Each on a line of its own, a caption and its list kept together: the popup of the tool.
    OneALine,
}

/// One item of the body laid as `rows` asks: after a separator in a row, or on a line of its own.
fn item<R>(ui: &mut Ui, rows: BarRows, add: impl FnOnce(&mut Ui) -> R) -> R {
    match rows {
        BarRows::InRow => {
            ui.separator();
            add(ui)
        }
        BarRows::OneALine => ui.horizontal(add).inner,
    }
}

/// Whether the box lays the option out: it stands in the box then, not on the bar.
fn placed(view: &ToolView<'_>, option: &BoxOption) -> bool {
    view.spec.layout.places(option)
}

/// Whether a mode group stands first, by the head: a group of many choices (the kind of a joint) or one placed first
/// (the kind of a relation) names what the tool makes; any other keeps its place in the row.
fn leads(view: &ToolView<'_>, group: &ModeGroup) -> bool {
    view.derived.choices_of(group).len() > LEADS_PAST || group.place == GroupPlace::First
}

/// The options of the bar in the released order, each an item of the body ([`BarRows`]): the leading groups, the
/// switches, the other mode groups (the way a circle is drawn), the presses.
fn bar_options(ui: &mut Ui, view: &ToolView<'_>, options: &OptionLook<'_>, rows: BarRows) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    let shown: Vec<&ModeGroup> = view
        .spec
        .modes
        .iter()
        .filter(|g| g.shown.holds(view.state) && !placed(view, &BoxOption::Mode(g.key.clone())))
        .collect();
    for group in shown.iter().copied().filter(|group| leads(view, group)) {
        events.extend(item(ui, rows, |ui| modes(ui, view, group, options)));
    }
    for switch in view
        .spec
        .switches
        .iter()
        .filter(|s| s.shown.holds(view.state) && !placed(view, &BoxOption::Switch(s.key.clone())))
    {
        events.extend(item(ui, rows, |ui| switch_box(ui, view, switch, options)));
    }
    for group in shown.iter().copied().filter(|group| !leads(view, group)) {
        events.extend(item(ui, rows, |ui| modes(ui, view, group, options)));
    }
    let presses: Vec<&PressSpec> = view
        .spec
        .presses
        .iter()
        .filter(|p| {
            let option = BoxOption::Press(p.key.clone());
            option_shown(view, &option) && !placed(view, &option)
        })
        .collect();
    // neighbours of icons alone are one item, as the buttons of a player stand together
    for run in presses.chunk_by(|a, b| matches!((&a.face, &b.face), (PressFace::Icon(_), PressFace::Icon(_)))) {
        item(ui, rows, |ui| {
            for press in run {
                events.extend(press_button(ui, view, press, options));
            }
        });
    }
    events
}

/// Whether the tool waits for the slot.
fn aimed(view: &ToolView<'_>, slot: &SlotSpec) -> bool {
    matches!(view.stage, Stage::Waiting { wanted: Wanted::Slot(waiting) } if *waiting == slot.key)
}

/// Whether the bar reads the slot out: shown, and by what it holds and the readouts of the bar. An optional slot
/// holding nothing stands too where the tool says what stands in its place ("Z (world)" of a circular pattern with no
/// axis picked, as the released bar said it).
fn read_out(view: &ToolView<'_>, slot: &SlotSpec, readouts: Readouts) -> bool {
    let held = !view.state.values(&slot.key).is_empty();
    slot.shown.holds(view.state)
        && match readouts {
            Readouts::None => false,
            Readouts::Asked => !held && aimed(view, slot),
            Readouts::All => {
                held || aimed(view, slot)
                    || (slot.need == Need::Optional
                        && view.derived.words_of(&OptionOf::Slot(slot.key.clone())).is_some())
            }
        }
}

/// The slots read out, each an item of the body ([`BarRows`]): a slot shows what it holds, and the slot aimed at while
/// it holds nothing what it asks for. The points a drawing lays are not picks to read; and a bar that tells the count
/// of the selection reads no slot besides it: the sketch's bars said only what the tool waits for, and the count at the
/// end.
fn bar_slots(ui: &mut Ui, view: &ToolView<'_>, look: &BarLook<'_>, rows: BarRows) -> Vec<ToolEvent> {
    let readouts = match (view.spec.flow, look.tally) {
        (Flow::Drawing(_), _) => Readouts::None,
        (_, Tally::Selected(_)) => Readouts::Asked,
        (Flow::Command | Flow::Action | Flow::Drag, Tally::Nothing) => Readouts::All,
    };
    let mut events = Vec::new();
    for slot in view.spec.slots.iter().filter(|s| read_out(view, s, readouts)) {
        events.extend(item(ui, rows, |ui| slot_readout(ui, view, slot, look)));
    }
    events
}

/// The ends outermost from the right, the count of what is selected beside them, as the bar always told it; laid
/// before the rest of the bar, which takes what is left of the row.
fn bar_ends(ui: &mut Ui, view: &ToolView<'_>, look: &BarLook<'_>) -> Vec<ToolEvent> {
    let gate = view.gate();
    let ends = EndsLook { ends: view.ends(), gate: &gate, words: look.words, palette: look.palette };
    let pressed = draw_ends(ui, &ends);
    tool_tally(ui, view, look);
    pressed
}

/// Weak words on the bar, cut short with an ellipsis where they would run past the end of what is left of the row,
/// the ends laid before them. Reported behaviour: the hint of the dimension tool ran on under "selected: 0" and Cancel.
fn weak_words(ui: &mut Ui, words: String) {
    // what is left of the row before it wraps, the ends laid already to the right of it
    let left = ui.available_size_before_wrap().x;
    let room = (left - ui.spacing().item_spacing.x * 2.0).max(0.0);
    let text = RichText::new(words).weak();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let needs = ui.fonts_mut(|fonts| fonts.layout_no_wrap(text.text().to_owned(), font, egui::Color32::WHITE)).size().x;
    let height = ui.spacing().interact_size.y;
    let _words =
        ui.allocate_ui_with_layout(egui::vec2(needs.min(room), height), Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(text).truncate())
        });
}

/// Which slots a bar reads out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Readouts {
    /// None.
    None,
    /// Only the slot aimed at while it holds nothing, by what it asks for.
    Asked,
    /// Every slot holding something, and the slot aimed at.
    All,
}

/// A switch of the workbench on the bar with nothing in hand: its key, its word and its state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestChip {
    /// Which switch.
    pub key: qymcad_tool::SwitchKey,
    /// Its word.
    pub word: MessageKey,
    /// Its state.
    pub lit: Lit,
}

/// Draws the bar of a workbench with nothing in hand ([`RestBar`]): its head, the switches of the workbench it holds
/// (construction of the sketch, as the released bar at rest held it), what a click does, the count it tells; answers
/// the switch set.
pub fn draw_rest_bar(ui: &mut Ui, rest: &RestBar, chips: &[RestChip], look: &BarLook<'_>) -> Vec<SwitchIs> {
    let mut set = Vec::new();
    // the tally first, outermost from the right, then the rest in what is left of the row, as on a tool's bar
    let _row = ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Tally::Selected(selected) = look.tally {
                tally(ui, look, Arg::count(selected));
            }
            let _rest = ui.with_layout(Layout::left_to_right(Align::Center).with_main_wrap(true), |ui| {
                named_head(ui, &Head { icon: &rest.icon, name: &rest.name }, look);
                ui.separator();
                for chip in chips {
                    let mut on = chip.lit == Lit::On;
                    if ui.checkbox(&mut on, look.words.say(&Phrase::of_key(chip.word.clone()))).clicked() {
                        set.push(SwitchIs { key: chip.key.clone(), is: chip.lit.flipped() });
                    }
                }
                weak_words(ui, look.words.say(&Phrase::of_key(rest.hint.clone())));
            });
        });
    });
    set
}

/// The count of a tool's bar, where the bar tells one: what the tool in hand holds in its slots - a tool takes the
/// selection into them and the selection is then empty, a slot the bar does not show left out - else, for a tool with
/// no slot shown, what is selected. Reported behaviour: the bar of every tool said "selected: 0" whatever was picked.
pub(super) fn tool_tally(ui: &mut Ui, view: &ToolView<'_>, look: &BarLook<'_>) {
    if let Tally::Selected(selected) = look.tally {
        // a slot the bar does not show (the edges of the projection once its source is the outline of the face) keeps
        // its picks for its way back, and they are not what the tool holds now; with no slot shown (a dimension
        // reopened, its picks taken when it was made) the count is the selection's, as for a tool of no slot
        let mut shown = view.spec.slots.iter().filter(|slot| slot.shown.holds(view.state)).peekable();
        let count = match shown.peek() {
            None => Arg::count(selected),
            Some(_) => Arg::count(shown.map(|slot| view.state.values(&slot.key).len()).sum::<usize>()),
        };
        tally(ui, look, count);
    }
}

/// The count at the end of a bar.
fn tally(ui: &mut Ui, look: &BarLook<'_>, count: Arg) {
    let told = Phrase::new(key!("opt-selected-n")).with("n", count);
    ui.label(RichText::new(look.words.say(&told)).weak());
}

/// The head of a bar as it is drawn: an icon and a name.
struct Head<'a> {
    icon: &'a IconRef,
    name: &'a MessageKey,
}

/// The head of the bar: the tool's icon and its name.
fn head(ui: &mut Ui, view: &ToolView<'_>, look: &BarLook<'_>) {
    named_head(ui, &Head { icon: &view.spec.head.icon, name: &view.spec.head.name }, look);
}

/// A head: its icon, then its name in strong words.
fn named_head(ui: &mut Ui, head: &Head<'_>, look: &BarLook<'_>) {
    if let Some(icon) = look.icons.icon(head.icon) {
        let _shown = icon_widget(ui, icon, HEAD_ICON);
    }
    ui.label(RichText::new(look.words.say(&Phrase::of_key(head.name.clone()))).strong());
}

/// What an option of a tool is drawn with, on the bar or in the box.
#[derive(Clone, Copy)]
pub(super) struct OptionLook<'a> {
    /// The words of the person's language.
    pub(super) words: &'a Words,
    /// The colours of the scheme.
    pub(super) palette: &'a Palette,
    /// The keys that press the buttons now.
    pub(super) tips: &'a dyn PressTips,
    /// Whether a mode group says its caption: not in a row of a box that is captioned already ("Point (A)" after the
    /// row's own "Point").
    pub(super) caption: GroupCaption,
    /// Where the option stands: on the bar of the tool, or in a box at the geometry.
    pub(super) among: Among,
}

/// Where an option is drawn, which decides how a mode group lays its choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Among {
    /// On the bar of the tool: a mode group is a drop-down list showing the choice in force.
    Bar,
    /// In a box at the geometry: a mode group is a row of buttons, a list past six choices.
    Box,
}

/// Whether a mode group drawn as an option says its caption.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GroupCaption {
    /// It says it.
    Said,
    /// The row says it already.
    Dropped,
}

/// AN OPTION OF THE TOOL, as the bar draws it and as the box draws the ones its layout places there: a mode group, a
/// switch, a one-shot button; nothing for one the spec does not declare or does not show now.
pub(super) fn draw_option(
    ui: &mut Ui,
    view: &ToolView<'_>,
    option: &BoxOption,
    look: &OptionLook<'_>,
) -> Vec<ToolEvent> {
    match option {
        BoxOption::Mode(key) => match view.spec.mode(key).filter(|g| g.shown.holds(view.state)) {
            Some(group) if look.caption == GroupCaption::Dropped => {
                modes(ui, view, &ModeGroup { caption: None, ..group.clone() }, look)
            }
            Some(group) => modes(ui, view, group, look),
            None => Vec::new(),
        },
        BoxOption::Switch(key) => match view.spec.switch(key).filter(|s| s.shown.holds(view.state)) {
            Some(switch) => switch_box(ui, view, switch, look),
            None => Vec::new(),
        },
        BoxOption::Press(key) => match view.spec.press(key).filter(|p| p.shown.holds(view.state)) {
            Some(press) => press_button(ui, view, press, look),
            None => Vec::new(),
        },
        BoxOption::Readout(key) => {
            if let Some(slot) = view.spec.slot(key).filter(|_| option_shown(view, option)) {
                let _said = ui.weak(look.words.say(&view.readout(slot)));
            }
            Vec::new()
        }
    }
}

/// Whether an option of the tool is drawn now: declared, and shown by its condition.
pub(super) fn option_shown(view: &ToolView<'_>, option: &BoxOption) -> bool {
    match option {
        BoxOption::Mode(key) => view.spec.mode(key).is_some_and(|g| g.shown.holds(view.state)),
        BoxOption::Switch(key) => view.spec.switch(key).is_some_and(|s| s.shown.holds(view.state)),
        BoxOption::Press(key) => {
            view.spec.press(key).is_some_and(|p| p.shown.holds(view.state)) && !view.derived.withheld.contains(key)
        }
        BoxOption::Readout(key) => {
            view.spec.slot(key).is_some_and(|slot| slot.shown.holds(view.state))
                && view.derived.words_of(&OptionOf::Slot(key.clone())).is_some()
        }
    }
}

/// An option with the words its spec says when the pointer rests on it (what a way of drawing does, what a switch
/// changes), as the released bar said them; an option with none says nothing more than its word.
fn hinted(response: egui::Response, hint: Option<&Phrase>, look: &OptionLook<'_>) -> egui::Response {
    match hint {
        Some(hint) => response.on_hover_text(look.words.say(hint)),
        None => response,
    }
}

/// A switch: a tick box, on or off, read at a glance as every tick box of the program; or a glyph held pressed in
/// while on, its face and its words under the pointer by its state (`SwitchLook::Held`).
fn switch_box(ui: &mut Ui, view: &ToolView<'_>, switch: &SwitchSpec, look: &OptionLook<'_>) -> Vec<ToolEvent> {
    let lit = view.lit(&switch.key);
    let mut on = lit == Lit::On;
    let pressed = match &switch.look {
        SwitchLook::Tick => {
            let shown = view.derived.switch_words(switch);
            let tick = ui.checkbox(&mut on, look.words.say(&shown.word));
            hinted(tick, shown.hint.as_ref(), look).clicked()
        }
        // a glyph pressed in while on, its face and its words under the pointer by its state, as the released lock
        SwitchLook::Held(faces) => {
            let face = if on { &faces.on } else { &faces.off };
            let tip = Phrase::of_key(face.tip.clone());
            let button = IconButton {
                icon: ButtonIcon::Glyph(glyph_of(face.glyph)),
                tip: ButtonTip::Words(&tip),
                state: if on { ButtonState::Selected } else { ButtonState::Idle },
                size: crate::number::BOX_GLYPH,
                words: look.words,
            };
            let shown = icon_button(ui, &button);
            // named by the switch's words for a reader of the screen, where the glyph alone says nothing
            let named = look.words.say(&view.derived.switch_words(switch).word);
            shown.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, &named));
            shown.clicked()
        }
        // the glyph and the words on a button pressed in while on, as the released "Pick axis"
        SwitchLook::Pressed(glyph) => {
            let shown = view.derived.switch_words(switch);
            let icon = Some(ButtonIcon::Glyph(glyph_of(*glyph)));
            let shape = Shape { size: crate::number::BOX_GLYPH, lit };
            let button = worded_button(ui, icon, look.words.say(&shown.word), shape);
            hinted(button, shown.hint.as_ref(), look).clicked()
        }
    };
    if pressed {
        vec![ToolEvent::Switched(SwitchIs { key: switch.key.clone(), is: lit.flipped() })]
    } else {
        Vec::new()
    }
}

/// A one-shot button: a glyph of the font of icons before its words when its spec names one, as the released presses
/// wore `ph::*` there; an icon of a theme or of a plugin is not drawn on the bar of a tool, the bar holding no icons.
/// Its hint ends with the key that presses it now, "U" or "Alt+U" while a field holds the keyboard, as the released
/// hint did: a person who pressed U in a field and got nothing learns to try Alt.
fn press_button(ui: &mut Ui, view: &ToolView<'_>, press: &PressSpec, look: &OptionLook<'_>) -> Vec<ToolEvent> {
    let shown = view.derived.press_words(press);
    let lit = if view.derived.lit.contains(&press.key) { Lit::On } else { Lit::Off };
    let button = press_face(ui, &PressDrawn { face: &press.face, word: &shown.word, lit }, look.words);
    let said = shown.hint.map(|hint| look.words.say(&hint));
    let hint = match look.tips.key_of(&view.spec.id, &press.key) {
        Some(key) => Some(said.map_or_else(|| key.clone(), |said| format!("{said}  ({key})"))),
        None => said,
    };
    let button = match hint {
        Some(hint) => button.on_hover_text(hint),
        None => button,
    };
    if button.clicked() { vec![ToolEvent::Pressed(press.key.clone())] } else { Vec::new() }
}

/// A one-shot button as it is drawn: what it shows, its word and whether it is lit.
struct PressDrawn<'a> {
    face: &'a PressFace,
    word: &'a Phrase,
    lit: Lit,
}

/// The button itself: a glyph before its word, or the glyph alone with its word under the pointer, said to a reader of
/// the screen too, where the sign alone says nothing.
fn press_face(ui: &mut Ui, press: &PressDrawn<'_>, words: &Words) -> egui::Response {
    let PressDrawn { face, word, lit } = *press;
    let size = crate::number::BOX_GLYPH;
    let icon = match face.icon() {
        Some(IconRef::Glyph(glyph)) => Some(ButtonIcon::Glyph(glyph_of(*glyph))),
        Some(IconRef::Builtin(_) | IconRef::Plugin(_)) | None => None,
    };
    match (face, icon) {
        (PressFace::Icon(_), Some(icon)) => {
            let state = if lit == Lit::On { ButtonState::Selected } else { ButtonState::Idle };
            let button = icon_button(ui, &IconButton { icon, tip: ButtonTip::Words(word), state, size, words });
            let named = words.say(word);
            button.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, lit == Lit::On, &named));
            button
        }
        (PressFace::Words | PressFace::IconWords(_) | PressFace::Icon(_), icon) => {
            worded_button(ui, icon, words.say(word), Shape { size, lit })
        }
    }
}

/// How many choices a drop-down list shows with no search over it: what is read at a glance.
const SEARCHED_PAST: usize = 12;

/// A drop-down list of choices as its search names it.
struct ChoicesSearch {
    id: egui::Id,
    count: usize,
}

/// The field of the search over a long drop-down list ([`SEARCHED_PAST`]), taking the keyboard as the list opens, and
/// what is typed into it; nothing for a short one. What was typed goes with the list as it closes.
fn choices_searched(ui: &mut Ui, of: &ChoicesSearch, words: &Words) -> String {
    if of.count <= SEARCHED_PAST {
        return String::new();
    }
    let kept = of.id.with("search");
    let open: Option<SearchTyped> = ui.data(|data| data.get_temp(kept));
    let field = kept.with("field");
    if open.is_none() {
        ui.memory_mut(|memory| memory.request_focus(field));
    }
    let mut typed = open.map(|open| open.text).unwrap_or_default();
    let width = FieldWidth::Points(SEARCH_WIDTH);
    SearchField { id: field, hint: key!("opt-choices-search"), words, width }.draw(ui, &mut typed);
    // the pass that only measures the list lays its widgets disabled, and a disabled field lets the keyboard go: the
    // list is open from the pass after it
    if !ui.is_sizing_pass() {
        ui.data_mut(|data| data.insert_temp(kept, SearchTyped { text: typed.clone() }));
    }
    typed
}

/// How many times the list `list` was closed with its search in it. A part of the key its popup is kept by: a list
/// narrowed by its search is laid as short as what it finds, and the toolkit opens a popup again at the size it was
/// last laid at - a list of forty cutters on two rows, its search without the keyboard.
fn times_searched(ui: &Ui, list: egui::Id) -> u64 {
    ui.data(|data| data.get_temp(list.with("searched"))).unwrap_or_default()
}

/// The list `list` stands closed: what was typed into its search goes, and the list opens next as if never opened.
fn search_put_away(ui: &Ui, list: egui::Id) {
    let times = times_searched(ui, list);
    ui.data_mut(|data| {
        if data.get_temp::<SearchTyped>(list.with("search")).is_some() {
            data.remove::<SearchTyped>(list.with("search"));
            data.insert_temp(list.with("searched"), times.saturating_add(1));
        }
    });
}

/// What is typed into the search of a drop-down list, kept while the list is open ([`search_put_away`]).
#[derive(Clone)]
struct SearchTyped {
    text: String,
}

/// The width of the field of the search of a drop-down list, in points: some thirty letters.
const SEARCH_WIDTH: f32 = 220.0;

/// A mode group: its caption, then its choices - on the bar a drop-down list showing the one in force, in a box a row
/// of buttons, a list past six; a choice the tool cannot take now is dimmed, not hidden. The choice in force chosen
/// again is told too: a drawing begun in it starts anew.
fn modes(ui: &mut Ui, view: &ToolView<'_>, group: &ModeGroup, look: &OptionLook<'_>) -> Vec<ToolEvent> {
    let words = look.words;
    let mut events = Vec::new();
    if let Some(caption) = &group.caption {
        ui.label(RichText::new(words.say(&Phrase::of_key(caption.clone()))).weak());
    }
    let current = view.chosen(group);
    let choices = view.derived.choices_of(group);
    let mut chose = |choice: &ChoiceKey| {
        events.push(ToolEvent::Chose(ModeIs { group: group.key.clone(), choice: choice.clone() }));
    };
    let can = |choice: &qymcad_tool::ModeChoice| {
        !view.derived.unavailable.contains(&ModeIs { group: group.key.clone(), choice: choice.key.clone() })
    };
    let refused = view.refusal_at(&InputRef::Mode(group.key.clone())).map(|refusal| Notice::of(refusal));
    // on the bar a group is a drop-down list; in a box a row of buttons, a list past six choices
    let as_list = match look.among {
        Among::Bar => true,
        Among::Box => choices.len() > LEADS_PAST,
    };
    if as_list {
        let shown = view.choice_word(group, current).map(|word| words.say(&word)).unwrap_or_default();
        // every choice in sight at once, no scroll: the list may run as tall as the window, and its popup is its own -
        // keyed by the tool and the count of its choices, as the toolkit keeps the size a popup was last laid at by its
        // key. Reported behaviour: the result of a loft, four choices, opened on three with a scroll bar after the
        // result of an extrusion, three choices under the same key, had been opened.
        let tall = ui.ctx().content_rect().height();
        let id = egui::Id::new("tool-modes").with(view.spec.id.tool.as_str()).with(group.key.as_str());
        let salt = id.with(choices.len()).with(times_searched(ui, id));
        let list = ComboBox::from_id_salt(salt).selected_text(shown).height(tall);
        // a click into the field of the search leaves the list open; a choice closes it
        let drawn = list.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
            let shown: Vec<_> = choices.iter().map(|choice| view.derived.choice_words(&group.key, choice)).collect();
            let typed = choices_searched(ui, &ChoicesSearch { id, count: choices.len() }, words);
            let names =
                shown.iter().map(|shown| FoundRow { depth: 0, name: FoundName::Phrase(&shown.word), also: None });
            let kept = kept_rows(names, &typed, words);
            let standing = choices.iter().zip(&shown).zip(kept).filter(|(_, kept)| *kept == Kept::Shown);
            // the rows scroll under the search, which stays
            egui::ScrollArea::vertical().id_salt(id.with("rows")).show(ui, |ui| {
                for ((choice, shown), _) in standing {
                    let button = Button::selectable(choice.key == *current, words.say(&shown.word));
                    if hinted(ui.add_enabled(can(choice), button), shown.hint.as_ref(), look).clicked() {
                        chose(&choice.key);
                        ui.close();
                    }
                }
            });
        });
        if drawn.inner.is_none() {
            search_put_away(ui, id);
        }
    } else {
        for choice in &choices {
            let shown = view.derived.choice_words(&group.key, choice);
            let button = Button::selectable(choice.key == *current, words.say(&shown.word));
            if hinted(ui.add_enabled(can(choice), button), shown.hint.as_ref(), look).clicked() {
                chose(&choice.key);
            }
        }
    }
    refused_mark(ui, refused.as_ref(), look);
    events
}

/// A slot on the bar: what it holds as its readout, or what it asks for while it holds nothing; lit while the pick
/// aims at it; marked in the tone of a refusal standing at it; and its reset, when it offers one and holds something.
fn slot_readout(ui: &mut Ui, view: &ToolView<'_>, slot: &SlotSpec, look: &BarLook<'_>) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    let held = view.state.values(&slot.key);
    let aimed_now = matches!(
        view.stage,
        Stage::Waiting { wanted: Wanted::Slot(waiting) } if *waiting == slot.key
    );
    // A slot that holds nothing and is aimed at says what it asks for, in the weak words of a readout, where its
    // readout will stand: "click the body edges", "Click a part on part A".
    if held.is_empty() && aimed_now {
        weak_words(ui, look.words.say(&view.ask(slot)));
        return events;
    }
    let said = if held.is_empty() { look.words.say(&view.ask(slot)) } else { look.words.say(&view.readout(slot)) };
    let refused = view.refusal_at(&InputRef::Slot(slot.key.clone())).map(|refusal| Notice::of(refusal));
    let aimed = matches!(
        view.stage,
        Stage::Waiting { wanted: Wanted::Slot(waiting) } if *waiting == slot.key
    );
    events.extend(slot_items(ui, view, &slot.key, look));
    // the words the tool gives the reset, after the cross, else the cross alone saying it resets
    let own = view.derived.words_of(&OptionOf::Reset(slot.key.clone()));
    let cross = (slot.reset == Reset::Offered && !held.is_empty())
        .then(|| own.as_ref().map_or_else(|| ph::X.to_owned(), |w| glyph_words(ph::X, &look.words.say(&w.word))));
    let readout = format!("{} {said}", ph::CROSSHAIR);
    let mark = refused.as_ref().map(|_| ph::WARNING);
    let row: Vec<&str> = [Some(readout.as_str()), mark, cross.as_deref()].into_iter().flatten().collect();
    kept_on_one_row(ui, &row);
    let mut text = RichText::new(readout);
    if aimed {
        text = text.strong().color(role_colour(look.palette, Role::UiAccent));
    } else if held.is_empty() {
        text = text.weak();
    }
    // the readout never breaks across two rows: it moves whole to the next, its reset beside it
    ui.add(egui::Label::new(text).extend());
    refused_mark(
        ui,
        refused.as_ref(),
        &OptionLook {
            words: look.words,
            palette: look.palette,
            tips: look.tips,
            caption: GroupCaption::Said,
            among: Among::Bar,
        },
    );
    if let Some(face) = cross {
        let hint = own.and_then(|w| w.hint).unwrap_or_else(|| Phrase::new(key!("cmd-reset")));
        let reset = ui.small_button(face).on_hover_text(look.words.say(&hint));
        if reset.clicked() {
            events.push(ToolEvent::ResetSlot(slot.key.clone()));
        }
    }
    events
}

/// The row of the bar broken before `pieces` - words and the buttons after them - where they would not all fit in what
/// is left of it, so a cross never stands a row under the words it lets go of.
fn kept_on_one_row(ui: &mut Ui, pieces: &[&str]) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let spacing = ui.spacing();
    let around = spacing.item_spacing.x + spacing.button_padding.x * 2.0;
    let width = |piece: &&str| {
        let laid = ui.fonts_mut(|fonts| fonts.layout_no_wrap((*piece).to_owned(), font.clone(), egui::Color32::WHITE));
        laid.size().x + around
    };
    let needs: f32 = pieces.iter().map(width).sum();
    if ui.layout().main_wrap() && needs > ui.available_size_before_wrap().x {
        ui.end_row();
    }
}

/// THE VALUES OF A SLOT ONE BY ONE, as the tool laid them for this take ([`qymcad_tool::SlotItem`]): each its words,
/// the pick of what it holds lit while that pick goes on, and a cross that takes it out, as the released loft bar
/// listed its sections ("1:Sketch 2", "contour 2/3", the cross).
fn slot_items(ui: &mut Ui, view: &ToolView<'_>, slot: &SlotKey, look: &BarLook<'_>) -> Vec<ToolEvent> {
    let mut events = Vec::new();
    for item in view.derived.items.iter().filter(|item| item.at.slot == *slot) {
        // a word on the bar never breaks across two rows: it moves whole to the next, its cross beside it
        let word = look.words.say(&item.word);
        let pick_words = item.pick.as_ref().map(|pick| glyph_words(ph::CROSSHAIR, &look.words.say(&pick.word)));
        let row: Vec<&str> = [Some(word.as_str()), pick_words.as_deref(), Some(ph::X)].into_iter().flatten().collect();
        kept_on_one_row(ui, &row);
        ui.add(egui::Label::new(RichText::new(word).weak()).extend());
        let does = |does| ToolEvent::Item(ItemEvent { at: item.at.clone(), does });
        if let (Some(pick), Some(words)) = (&item.pick, pick_words) {
            let mut button = ui.selectable_label(pick.lit == Lit::On, words);
            if let Some(hint) = &pick.hint {
                button = button.on_hover_text(look.words.say(hint));
            }
            if button.clicked() {
                events.push(does(ItemDoes::Pick));
            }
        }
        if ui.small_button(ph::X).on_hover_text(look.words.say(&item.out_hint)).clicked() {
            events.push(does(ItemDoes::Out));
        }
        ui.separator();
    }
    events
}

/// The mark of a refusal standing at a slot or a mode, its words on hover; the words themselves are on the plate.
fn refused_mark(ui: &mut Ui, refused: Option<&Notice>, look: &OptionLook<'_>) {
    if let Some(notice) = refused {
        let _mark = tone_mark(ui, notice, look.palette, look.words);
    }
}
