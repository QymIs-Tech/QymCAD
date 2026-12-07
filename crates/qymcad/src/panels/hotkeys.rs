//! THE PAGE OF THE KEYS in the settings ("Keyboard"): every action the program answers, area by area, with its key as
//! this system writes it and what it does - the general rows first, then each workbench's commands - and the way to
//! change a key.
//!
//! Laid out for the question a person brings to it, "what is the key for X": a filter on top (by the words of any
//! language through the one search rule, or by the key), the areas below. A key of a workbench is a button: pressed,
//! the window waits for the next press and binds it through the settings' one door; a key another action holds is a
//! question (swap, take it, keep as it was), a key the system keeps is refused in words where the person looks. The
//! keys every program gives an action (Esc, Enter, Delete, F2) are marked fixed. Under the table: the rule of Alt in a
//! field, which a person would never guess, and how to change a key.

use egui_phosphor::regular as ph;
use qymcad_home::Platform;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_settings::hotkeys::{
    ActionId, BindOutcome, BindRequest, Binding, Clash, ClashChoice, HotkeyRow, HotkeySettings, Rebind, ResetOutcome,
};
use qymcad_settings::{FieldId, SettingValue, SettingsChange};
use qymcad_shell::{ModalChange, ModalWait, ShellRequest};
use qymcad_ui::{NoticeSize, SettingsAsk};
use qymcad_words::{Query, Words};

use crate::ask::Ask;
use crate::help_tables::{KeyArea, every_key_row, key_areas};

/// What the grid of an area is told apart by.
const KEYS_GRID: &str = "settings-keys";
/// The narrowest key button, points: a single letter still gets a target worth aiming at.
const KEY_WIDTH: f32 = 110.0;

/// The narrowest column of the words of what a row does, points: on a page narrower than the keys need, the words
/// still wrap in a column worth reading.
const LEAST_WHAT: f32 = 140.0;

/// The widths of the three columns of the table of keys, points.
#[derive(Clone, Copy)]
struct Columns {
    /// The key.
    key: f32,
    /// The words of what a row does.
    what: f32,
    /// The buttons that clear a key or put the factory one back.
    tools: f32,
}

/// THE PAGE OF THE KEYS and what it waits for.
#[derive(Default)]
pub(crate) struct Hotkeys {
    /// What is typed in the filter.
    filter: String,
    /// The action whose key the window waits for.
    waiting: Option<ActionId>,
    /// A press another action holds the key of, waiting for the person's choice.
    clash: Option<Clash>,
    /// Why the last press could not be taken, said under the row waiting.
    refused: Option<Phrase>,
}

impl Hotkeys {
    /// THE PAGE OF THE KEYS in the settings window: the press waited for, the filter and the way back to the factory
    /// keys, the areas and their rows, the notes under them. The settings page scrolls; the table has no scroll of
    /// its own.
    pub(crate) fn page(&mut self, ui: &mut egui::Ui, world: &crate::program::World) -> Vec<Ask> {
        let kept = ui.ctx().data_mut(|data| {
            let asked = data.get_temp::<KeepAsked>(keep_id());
            data.remove::<KeepAsked>(keep_id());
            asked
        });
        if kept.is_some() {
            self.clash = None;
        }
        let shown = Shown {
            words: &world.words,
            keys: &world.store.settings().hotkeys,
            rows: every_key_row(world),
            palette: &world.looks.palette,
            width: ui.available_width(),
        };
        let mut asks = self.capture(ui, &shown);
        asks.extend(self.top(ui, &shown));
        ui.separator();
        let areas = key_areas(world);
        let query = Query::new(&self.filter);
        let mut found = 0_usize;
        for area in &areas {
            let rows: Vec<&HotkeyRow> =
                area.rows.iter().filter(|row| query.as_ref().is_none_or(|query| matches(&shown, row, query))).collect();
            if rows.is_empty() {
                continue;
            }
            found += rows.len();
            asks.extend(self.area(ui, &shown, area, &rows));
            ui.add_space(10.0);
        }
        if found == 0 {
            let nothing = Phrase::new(key!("hotkeys-nothing")).with("q", Arg::Text(self.filter.trim().to_owned()));
            ui.weak(shown.words.say(&nothing));
        }
        ui.separator();
        for note in [key!("hotkeys-note"), key!("hotkeys-alt-note"), key!("hotkeys-rebind-note")] {
            ui.add(egui::Label::new(egui::RichText::new(shown.words.say_key(note)).weak().small()).wrap());
        }
        let pass = ui.ctx().cumulative_pass_nr();
        ui.ctx().data_mut(|data| {
            if self.clash.is_some() {
                data.insert_temp(asked_id(), ClashAsked { pass });
            } else {
                data.remove::<ClashAsked>(asked_id());
            }
        });
        asks
    }
}

/// The question of a clash standing on the page, marked with the pass of the frame that drew it: what tells the frame
/// that reads the keys before the window is drawn that Esc is the question's.
#[derive(Clone, Copy)]
struct ClashAsked {
    pass: u64,
}

/// Esc taken for the question of a clash: the page answers "Keep as it was" when it is next drawn.
#[derive(Clone, Copy)]
struct KeepAsked;

/// Where the page marks the question standing.
fn asked_id() -> egui::Id {
    egui::Id::new("settings-keys-clash-asked")
}

/// Where Esc taken for the question waits for the page.
fn keep_id() -> egui::Id {
    egui::Id::new("settings-keys-clash-keep")
}

/// ESC WHILE THE QUESTION OF A CLASH STANDS is the question's: taken from the frame before the tool in hand reads the
/// keys, it answers "Keep as it was" and the tool behind the settings keeps its stage. The question counts as standing
/// when the page drew it in the last frame or this one, so a window closed since takes no Esc. Reported behaviour: Esc
/// at the question left it standing and put down the tool behind the settings.
pub(crate) fn esc_taken(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    let asked = ctx.data(|data| data.get_temp::<ClashAsked>(asked_id()));
    let stands = asked.is_some_and(|asked| asked.pass.saturating_add(1) >= pass);
    if stands && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        ctx.data_mut(|data| data.insert_temp(keep_id(), KeepAsked));
    }
}

/// What the window reads of the program this frame.
struct Shown<'a> {
    words: &'a Words,
    keys: &'a HotkeySettings,
    rows: Vec<HotkeyRow>,
    palette: &'a qymcad_scheme::Palette,
    /// The width of the page, points: a description wraps instead of stretching it.
    width: f32,
}

impl Shown<'_> {
    /// The key of `action` as this system writes it; empty when it has none.
    fn label(&self, action: &ActionId) -> String {
        self.words.key_label(&self.keys.binding(&self.rows, action).portable())
    }

    /// What `action` does.
    fn what(&self, action: &ActionId) -> String {
        self.rows
            .iter()
            .find(|row| row.action == *action)
            .map(|row| self.words.say(&Phrase::of_key(row.what.clone())))
            .unwrap_or_default()
    }
}

/// Whether a row answers the filter: by what it does, in the shown language or in English, or by its key.
fn matches(shown: &Shown<'_>, row: &HotkeyRow, query: &Query) -> bool {
    if shown.words.matches(query, &Phrase::of_key(row.what.clone())).is_some() {
        return true;
    }
    let portable = shown.keys.binding(&shown.rows, &row.action).portable().to_lowercase();
    let label = shown.label(&row.action).to_lowercase();
    portable.contains(query.as_str()) || label.contains(query.as_str())
}

/// The settings' change carrying `keys`.
fn change_to(keys: HotkeySettings) -> Ask {
    Ask::Settings(SettingsAsk::Change(SettingsChange { field: FieldId::Hotkeys, value: SettingValue::Hotkeys(keys) }))
}

/// The person's input given back when the window stops waiting for a key.
fn release() -> Ask {
    Ask::Shell(ShellRequest::Modal(ModalChange::End(ModalWait::KeyCapture)))
}

impl Hotkeys {
    /// THE PRESS THE WINDOW WAITS FOR: Esc stops waiting, Backspace leaves the action without a key, any other key
    /// with its Ctrl and Shift is bound. Alt is no part of a binding (it reaches a key from a field), so a press with
    /// it is refused in words and the window keeps waiting.
    fn capture(&mut self, ui: &egui::Ui, shown: &Shown<'_>) -> Vec<Ask> {
        let Some(action) = self.waiting.clone() else { return Vec::new() };
        let pressed = ui.input(|input| {
            input.events.iter().find_map(|event| {
                if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = event {
                    Some(qymcad_ui::Pressed { key: *key, modifiers: *modifiers })
                } else {
                    None
                }
            })
        });
        let Some(pressed) = pressed else { return Vec::new() };
        if pressed.key == egui::Key::Escape {
            self.stop();
            return vec![release()];
        }
        let binding = if pressed.key == egui::Key::Backspace {
            Binding::Unbound
        } else if pressed.modifiers.alt {
            self.refused = Some(Phrase::new(key!("hotkeys-no-alt")));
            return Vec::new();
        } else if let Some(chord) = qymcad_ui::pressed_chord(pressed) {
            Binding::Chord(chord)
        } else {
            self.refused = Some(Phrase::new(key!("hotkeys-reserved")));
            return Vec::new();
        };
        let mut keys = shown.keys.clone();
        match keys.bind(&shown.rows, Platform::current(), BindRequest { action, binding }) {
            BindOutcome::Bound => {
                self.stop();
                vec![release(), change_to(keys)]
            }
            BindOutcome::Clash(clash) => {
                self.stop();
                self.clash = Some(clash);
                vec![release()]
            }
            BindOutcome::Refused(why) => {
                self.refused = Some(why);
                Vec::new()
            }
        }
    }

    /// Stop waiting for a key.
    fn stop(&mut self) {
        self.waiting = None;
        self.refused = None;
    }

    /// The filter, and the way back to the factory keys of every area once a key is changed.
    fn top(&mut self, ui: &mut egui::Ui, shown: &Shown<'_>) -> Vec<Ask> {
        let mut asks = Vec::new();
        let _row = ui.horizontal(|ui| {
            ui.label(ph::MAGNIFYING_GLASS);
            let hint = shown.words.say_key(key!("hotkeys-filter-hint"));
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.filter).hint_text(hint.clone()).desired_width(shown.width * 0.6),
            );
            field.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, &hint));
            if !self.filter.is_empty()
                && ui.button(ph::X).on_hover_text(shown.words.say_key(key!("hotkeys-filter-clear"))).clicked()
            {
                self.filter.clear();
            }
            if !shown.keys.changed().is_empty() && ui.button(shown.words.say_key(key!("hotkeys-reset-all"))).clicked() {
                self.clash = None;
                asks.push(change_to(HotkeySettings::default()));
            }
        });
        asks
    }

    /// One area: its caption, the way back to its factory keys, and its rows.
    fn area(&mut self, ui: &mut egui::Ui, shown: &Shown<'_>, area: &KeyArea, rows: &[&HotkeyRow]) -> Vec<Ask> {
        let mut asks = Vec::new();
        let changed = shown.keys.changed();
        let _caption = ui.horizontal(|ui| {
            ui.strong(shown.words.say(&area.caption));
            if area.rows.iter().any(|row| changed.contains(&row.action))
                && ui.small_button(shown.words.say_key(key!("hotkeys-reset-area"))).clicked()
            {
                let mut keys = shown.keys.clone();
                keys.reset_area(&shown.rows, &area.area);
                asks.push(change_to(keys));
            }
        });
        let columns = columns(ui, shown);
        let _grid = egui::Grid::new(egui::Id::new(KEYS_GRID).with(area.area.as_str()))
            .num_columns(3)
            .min_col_width(0.0)
            .striped(true)
            .show(ui, |ui| {
                for row in rows {
                    asks.extend(self.key_cell(ui, shown, row, columns.key));
                    let _what = ui.vertical(|ui| {
                        ui.set_width(columns.what);
                        ui.add(egui::Label::new(shown.words.say(&Phrase::of_key(row.what.clone()))).wrap());
                        asks.extend(self.row_status(ui, shown, &row.action));
                    });
                    asks.extend(row_tools(ui, shown, row, &changed, columns.tools));
                    ui.end_row();
                }
            });
        asks
    }

    /// THE KEY OF A ROW: a fixed key as text with its lock; any other a button that starts waiting for a press.
    fn key_cell(&mut self, ui: &mut egui::Ui, shown: &Shown<'_>, row: &HotkeyRow, wide: f32) -> Vec<Ask> {
        let label = shown.label(&row.action);
        if row.rebind == Rebind::Fixed {
            let _fixed = ui
                .horizontal(|ui| {
                    ui.set_min_width(wide);
                    ui.label(egui::RichText::new(&label).monospace().strong());
                    ui.weak(ph::LOCK_SIMPLE)
                })
                .inner
                .on_hover_text(shown.words.say_key(key!("hotkeys-fixed")));
            return Vec::new();
        }
        let waiting = self.waiting.as_ref() == Some(&row.action);
        let text = if waiting {
            egui::RichText::new(shown.words.say_key(key!("hotkeys-press"))).italics()
        } else if label.is_empty() {
            egui::RichText::new(shown.words.say_key(key!("hotkeys-unbound"))).italics().weak()
        } else {
            egui::RichText::new(&label).monospace().strong()
        };
        let pressed = ui.add(egui::Button::new(text).selected(waiting).min_size(egui::vec2(wide, 0.0))).clicked();
        if pressed && !waiting {
            self.waiting = Some(row.action.clone());
            self.refused = None;
            self.clash = None;
            ui.ctx().memory_mut(egui::Memory::stop_text_input);
            return vec![Ask::Shell(ShellRequest::Modal(ModalChange::Begin(ModalWait::KeyCapture)))];
        }
        Vec::new()
    }

    /// UNDER WHAT A ROW DOES: what the window waits for, why a press was refused, or the question of a clash - where
    /// the person looks, not at the top of a table scrolled far down.
    fn row_status(&mut self, ui: &mut egui::Ui, shown: &Shown<'_>, action: &ActionId) -> Vec<Ask> {
        if let Some(clash) = self.clash.clone().filter(|clash| clash.asking == *action) {
            return self.clash_question(ui, shown, clash);
        }
        if self.waiting.as_ref() != Some(action) {
            return Vec::new();
        }
        let notice = match &self.refused {
            Some(why) => Notice { tone: Tone::Refusal, phrase: why.clone() },
            None => Notice { tone: Tone::Info, phrase: Phrase::new(key!("hotkeys-waiting")) },
        };
        let _said = qymcad_ui::say(ui, &notice, NoticeSize::Small, shown.palette, shown.words);
        Vec::new()
    }

    /// The question of a key another action holds: swap the keys, take it and leave the other without one, or keep as
    /// it was.
    fn clash_question(&mut self, ui: &mut egui::Ui, shown: &Shown<'_>, clash: Clash) -> Vec<Ask> {
        let holder = shown.what(&clash.holder);
        let taken = Phrase::new(key!("hotkeys-taken"))
            .with("key", Arg::Text(shown.words.key_label(&clash.binding.portable())))
            .with("what", Arg::Text(holder.clone()));
        let _said = qymcad_ui::say(
            ui,
            &Notice { tone: Tone::Warning, phrase: taken },
            NoticeSize::Small,
            shown.palette,
            shown.words,
        );
        let mut choice = None;
        let mut keep = false;
        let _choices = ui.horizontal_wrapped(|ui| {
            let old = shown.label(&clash.asking);
            let swap_tip = Phrase::new(key!("hotkeys-swap-tip"))
                .with("what", Arg::Text(holder.clone()))
                .with("key", Arg::Text(old));
            if ui.button(shown.words.say_key(key!("hotkeys-swap"))).on_hover_text(shown.words.say(&swap_tip)).clicked()
            {
                choice = Some(ClashChoice::Swap);
            }
            let take_tip = Phrase::new(key!("hotkeys-take-tip")).with("what", Arg::Text(holder.clone()));
            if ui.button(shown.words.say_key(key!("hotkeys-take"))).on_hover_text(shown.words.say(&take_tip)).clicked()
            {
                choice = Some(ClashChoice::Unbind);
            }
            if ui.button(shown.words.say_key(key!("hotkeys-cancel"))).clicked() {
                keep = true;
            }
        });
        if keep {
            self.clash = None;
        }
        let Some(choice) = choice else { return Vec::new() };
        self.clash = None;
        let mut keys = shown.keys.clone();
        keys.settle(&shown.rows, clash, choice);
        vec![change_to(keys)]
    }
}

/// THE WIDTHS OF THE COLUMNS, measured as the released window measured them (`columns`): the key column as wide as
/// its widest words (a chord, "press a key", "no key") on a button, the tools as two small buttons, the words of what
/// a row does the rest, the gaps of the grid counted. Guessed, the columns came out wider than the page, the window
/// widened to hold them and the next frame laid them wider still. Reported behaviour: the settings window crept
/// to the right on its own.
fn columns(ui: &egui::Ui, shown: &Shown<'_>) -> Columns {
    let words = |text: egui::RichText| {
        egui::WidgetText::from(text)
            .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button)
            .size()
            .x
    };
    let chords = shown.rows.iter().map(|row| words(egui::RichText::new(shown.label(&row.action)).monospace().strong()));
    let waits = [
        words(egui::RichText::new(shown.words.say_key(key!("hotkeys-press"))).italics()),
        words(egui::RichText::new(shown.words.say_key(key!("hotkeys-unbound"))).italics()),
    ];
    let spacing = ui.spacing();
    // the lock beside a fixed key, and the frame of a button round the words
    let lock = spacing.item_spacing.x + spacing.icon_width;
    let widest = chords.chain(waits).fold(0.0_f32, f32::max) + lock + 2.0 * spacing.button_padding.x;
    let key = widest.max(KEY_WIDTH);
    let tools = 2.0 * spacing.interact_size.y + spacing.item_spacing.x;
    let gaps = 2.0 * spacing.item_spacing.x;
    Columns { key, tools, what: (shown.width - key - tools - gaps).max(LEAST_WHAT) }
}

/// The tools of a row: back to the factory key once changed, and without a key once bound.
fn row_tools(ui: &mut egui::Ui, shown: &Shown<'_>, row: &HotkeyRow, changed: &[ActionId], wide: f32) -> Vec<Ask> {
    let mut asks = Vec::new();
    if row.rebind == Rebind::Fixed {
        let _empty = ui.allocate_space(egui::vec2(wide, 0.0));
        return asks;
    }
    let _tools = ui.horizontal(|ui| {
        ui.set_min_width(wide);
        if !shown.label(&row.action).is_empty()
            && ui.small_button(ph::X).on_hover_text(shown.words.say_key(key!("hotkeys-clear"))).clicked()
        {
            let mut keys = shown.keys.clone();
            if keys.bind(
                &shown.rows,
                Platform::current(),
                BindRequest { action: row.action.clone(), binding: Binding::Unbound },
            ) == BindOutcome::Bound
            {
                asks.push(change_to(keys));
            }
        }
        if changed.contains(&row.action) {
            let factory = shown.words.key_label(&row.factory.portable());
            let tip = Phrase::new(key!("hotkeys-default-is")).with("key", Arg::Text(factory));
            if ui.small_button(ph::ARROW_COUNTER_CLOCKWISE).on_hover_text(shown.words.say(&tip)).clicked() {
                let mut keys = shown.keys.clone();
                if keys.reset(&shown.rows, &row.action) == ResetOutcome::Reset {
                    asks.push(change_to(keys));
                }
            }
        }
    });
    asks
}
