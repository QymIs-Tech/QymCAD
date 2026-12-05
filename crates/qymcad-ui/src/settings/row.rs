//! THE ROWS OF THE SETTINGS WINDOW: how each row is drawn by the kind of its value.

use super::{
    Card, Choice, ChoiceItem, ChoiceList, DisplayName, Drawn, Element, FieldId, Formula, HelpLanguageChoice, Id, Key,
    Labelled, LanguageChoice, Notice, NumberKind, Phrase, Projection, RichText, RowKind, RowRange, SettingRow,
    SettingValue, SettingsChange, SettingsStore, SettingsView, StepWords, Switched, Tone, Ui, Words, choice, key, ph,
    tol,
};

/// How a row stands in the window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RowLook {
    /// The name, the control beside it, the line of what it does under them.
    Inline,
    /// The name on a line of its own, the variants side by side under it: a list of names too long to share a line.
    Stacked,
    /// The name, then a dropping list: more variants than a line holds.
    Dropping,
    /// The name, then a slider and the number.
    Slider,
    /// The name, then two step buttons, the number and the button back to the factory value.
    StepsBefore,
    /// The name, then a step button each side of the number, each saying what it does when pointed at.
    StepsAround(StepWords),
    /// The name strong over the panel and the line of what it does.
    Panel,
    /// The whole row drawn by the caller: what draws and the adapter for the next start, which say more than a name
    /// and a line.
    Own,
}

/// The most variants a choice lays side by side; more drop down from a list, unless the row asks for them inline.
const SIDE_BY_SIDE: usize = 4;

/// How a row stands: the element its owner asked for, else its kind's own.
fn look_of(row: &SettingRow) -> RowLook {
    match (row.element, &row.kind) {
        (Element::Own, _) => RowLook::Own,
        (_, RowKind::Panel) => RowLook::Panel,
        // a few variants stand on the line of the name now that the names stand in a column of their own
        (Element::Stacked, RowKind::Choice(items)) if items.len() <= SIDE_BY_SIDE => RowLook::Inline,
        (Element::Stacked, _) | (_, RowKind::Resource(_) | RowKind::Language) => RowLook::Stacked,
        (Element::Dropping, _) => RowLook::Dropping,
        (Element::Slider, _) => RowLook::Slider,
        (Element::StepsBefore, _) => RowLook::StepsBefore,
        (Element::StepsAround(words), _) => RowLook::StepsAround(words),
        (Element::OfKind | Element::Page, RowKind::Choice(items)) if items.len() > SIDE_BY_SIDE => RowLook::Dropping,
        // asked inline, or a kind whose own element is on the line of its name
        (Element::Inline | Element::OfKind | Element::Page, _) => RowLook::Inline,
    }
}

/// One row: its name, its control by kind, and the line that says what it does. A tick box carries its name beside
/// it and says what it does when pointed at. Answers the change made, if any.
pub(super) fn draw_row(ui: &mut Ui, row: &SettingRow, drawn: &mut Drawn<'_, '_>) -> Option<SettingsChange> {
    // the step of a turn stands greyed while snapping is off: it is the step the snap turns by, as released
    let snapping = drawn.view.store.value(&FieldId::SnapInference);
    let idle = row.field == FieldId::TurnStep && snapping == SettingValue::Switch(Switched::Off);
    ui.add_enabled_ui(!idle, |ui| draw_row_live(ui, row, drawn)).inner
}

/// What a row is drawn with, read once: its value, its id, its name, and the line of what it does, in words.
struct RowParts<'a> {
    value: &'a SettingValue,
    id: Id,
    name: &'a str,
    hint: Option<&'a str>,
}

/// The control of a row by its kind and how it stands; the value chosen on it, if one was.
fn row_control(ui: &mut Ui, row: &SettingRow, parts: &RowParts<'_>, drawn: &mut Drawn<'_, '_>) -> Option<SettingValue> {
    let words = drawn.view.words;
    match (&row.kind, look_of(row)) {
        (RowKind::Switch, _) => switch_row(ui, parts.value, parts.name, parts.hint),
        (RowKind::Panel, RowLook::Own) => drawn.host.fill(ui, row, parts.value),
        (RowKind::Resource(_) | RowKind::Panel, RowLook::Panel) => {
            ui.add_space(4.0);
            ui.label(RichText::new(parts.name).strong());
            if let Some(hint) = parts.hint {
                ui.label(RichText::new(hint).small().weak());
            }
            drawn.host.fill(ui, row, parts.value)
        }
        (RowKind::Resource(_) | RowKind::Panel, _) => {
            ui.label(parts.name);
            drawn.host.fill(ui, row, parts.value)
        }
        (RowKind::Language, _) => {
            ui.label(parts.name);
            ui.horizontal_wrapped(|ui| language_row(ui, parts.value, drawn.view)).inner
        }
        (RowKind::Choice(items), RowLook::Stacked) => {
            ui.label(parts.name);
            ui.horizontal_wrapped(|ui| {
                choice_row(ui, &ChoiceRow { id: parts.id, items, value: parts.value, words, look: RowLook::Inline })
            })
            .inner
        }
        (RowKind::Choice(items), look) => {
            ui.horizontal(|ui| {
                name_cell(ui, parts.name, parts.hint);
                choice_row(ui, &ChoiceRow { id: parts.id, items, value: parts.value, words, look })
            })
            .inner
        }
        (RowKind::Number(range), RowLook::Slider) => slider_row(ui, row, range, parts.value, drawn),
        (RowKind::Number(range), RowLook::StepsBefore) => stepped_row(ui, row, range, parts.value, drawn),
        (RowKind::Number(range), RowLook::StepsAround(steps)) => {
            steps_around_row(ui, &Around { row, range, steps, value: parts.value }, drawn.view.words)
        }
        (RowKind::Number(range), _) => {
            ui.horizontal(|ui| {
                name_cell(ui, parts.name, parts.hint);
                number_row(ui, range, parts.value, drawn)
            })
            .inner
        }
    }
}

/// The lines under a row: its hint where its name stands alone (a stacked choice, the languages) and says why, and
/// what the mouse layout chosen does.
fn row_lines(ui: &mut Ui, row: &SettingRow, parts: &RowParts<'_>, view: &SettingsView<'_>) {
    // The field of view says why it stands greyed, and only then: under the perspective it needs no word.
    let said_why = row.field != FieldId::FieldOfView || !perspective(view.store);
    // a row with its name in the column of names says its hint on the name; a stacked row or the languages under it
    let under = matches!(row.kind, RowKind::Language)
        || matches!((&row.kind, look_of(row)), (RowKind::Choice(_), RowLook::Stacked));
    if under
        && said_why
        && let Some(hint) = parts.hint
    {
        ui.label(RichText::new(hint).small().weak());
    }
    if row.field == FieldId::Mouse
        && let Some(hint) = chosen_hint(row, parts.value)
    {
        // The layout of the mouse says what the chosen one does on a line under its list, the line following the
        // pick: a layout is learnt by reading what it does, and a hint has to be summoned first.
        ui.label(RichText::new(view.words.say_key(hint)).small().weak());
    }
}

/// One row as [`draw_row`] draws it, live or greyed by the frame around it.
fn draw_row_live(ui: &mut Ui, row: &SettingRow, drawn: &mut Drawn<'_, '_>) -> Option<SettingsChange> {
    let words = drawn.view.words;
    let value = drawn.view.store.value(&row.field);
    let id = drawn.state.id.with(&row.field);
    let name = words.say_key(row.label);
    let hint = row.hint.map(|hint| words.say_key(hint));
    if row.field == FieldId::Engine && drawn.view.card == Card::Absent {
        // No card to choose: the row says the card's engine is unavailable instead of offering it.
        let notice = Notice { tone: Tone::Warning, phrase: Phrase::new(key!("settings-gpu-unavailable")) };
        let _said = crate::voice::say(ui, &notice, crate::voice::NoticeSize::Small, drawn.view.palette, words);
        return None;
    }
    if row.field == FieldId::Antialiasing {
        return antialiasing_row(ui, row, &value, drawn)
            .map(|value| SettingsChange { field: row.field.clone(), value });
    }
    let parts = RowParts { value: &value, id, name: &name, hint: hint.as_deref() };
    let changed = row_control(ui, row, &parts, drawn);
    row_lines(ui, row, &parts, drawn.view);
    changed.map(|value| SettingsChange { field: row.field.clone(), value })
}

/// What the variant chosen in a choice row does, when it says.
fn chosen_hint(row: &SettingRow, value: &SettingValue) -> Option<Key> {
    let RowKind::Choice(items) = &row.kind else { return None };
    let SettingValue::Choice(code) = value else { return None };
    items.iter().find(|item| item.code == code.as_str()).and_then(|item| item.hint)
}

/// Whether the view looks through the perspective projection.
fn perspective(store: &SettingsStore) -> bool {
    store.value(&FieldId::Projection) == SettingValue::Choice(Projection::Perspective.code().into())
}

/// The antialiasing: the card's alone, so it stands greyed while the processor draws, and the line under it says the
/// price of the setting where it applies (the next start) and why it does not apply where it does not.
fn antialiasing_row(
    ui: &mut Ui,
    row: &SettingRow,
    value: &SettingValue,
    drawn: &Drawn<'_, '_>,
) -> Option<SettingValue> {
    let words = drawn.view.words;
    let engine = drawn.view.store.value(&FieldId::Engine);
    let on_card =
        drawn.view.card == Card::Offered && engine == SettingValue::Choice(qymcad_settings::Engine::Gpu.code().into());
    let RowKind::Choice(all) = &row.kind else { return None };
    // the counts the card planned takes, as probed on it; every count while no card was planned (the row is greyed)
    let card = drawn.view.samples.as_ref();
    let offered = card.map(|card| card.offered(all));
    let items = offered.as_deref().unwrap_or(all);
    let id = drawn.state.id.with(&row.field);
    let changed = ui
        .add_enabled_ui(on_card, |ui| {
            ui.horizontal(|ui| {
                name_cell(ui, &words.say_key(row.label), hint_of(row, words).as_deref());
                choice_row(ui, &ChoiceRow { id, items, value, words, look: RowLook::Inline })
            })
            .inner
        })
        .inner;
    if let Some(differs) = card.filter(|_| on_card).and_then(|card| card.differs(value)) {
        ui.label(RichText::new(words.say(&differs)).small());
    }
    let under =
        if on_card { row.hint.unwrap_or(key!("settings-msaa-restart")) } else { key!("settings-msaa-needs-gpu") };
    ui.label(RichText::new(words.say_key(under)).small().weak());
    changed
}

/// A number row drawn as a slider and its number. The field of view stands greyed while the projection is not the
/// perspective one: it changes nothing then.
fn slider_row(
    ui: &mut Ui,
    row: &SettingRow,
    range: &RowRange,
    value: &SettingValue,
    drawn: &Drawn<'_, '_>,
) -> Option<SettingValue> {
    let SettingValue::Number(number) = value else {
        return None;
    };
    let enabled = row.field != FieldId::FieldOfView || perspective(drawn.view.store);
    let mut shown = *number;
    let ends = range.spec.range.min()..=range.spec.range.max();
    let changed = ui
        .add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                name_cell(ui, &drawn.view.words.say_key(row.label), hint_of(row, drawn.view.words).as_deref());
                let unit = unit_of(range).map(|unit| drawn.view.words.say_key(unit));
                let mut slider =
                    egui::Slider::new(&mut shown, ends).step_by(range.step).suffix(unit.unwrap_or_default());
                // a whole number (the opacity of a bar, in percent) is written whole, as the released slider of a whole
                // number wrote it: "60 %", not "60.0 %"
                if range.spec.number == NumberKind::Whole {
                    slider = slider.max_decimals(0);
                }
                ui.add(slider).changed()
            })
            .inner
        })
        .inner;
    changed.then_some(SettingValue::Number(shown))
}

/// A number row stepped by two buttons, its number after them so they stay put as it grows, and the button back to
/// the factory value. Applied live, a dragged scale would move the field from under the pointer.
fn stepped_row(
    ui: &mut Ui,
    row: &SettingRow,
    range: &RowRange,
    value: &SettingValue,
    drawn: &Drawn<'_, '_>,
) -> Option<SettingValue> {
    let SettingValue::Number(number) = value else {
        return None;
    };
    ui.horizontal(|ui| {
        name_cell(ui, &drawn.view.words.say_key(row.label), hint_of(row, drawn.view.words).as_deref());
        let mut next = None;
        if ui.small_button("-").clicked() {
            next = Some(number - range.step);
        }
        if ui.small_button("+").clicked() {
            next = Some(number + range.step);
        }
        ui.label(drawn.view.words.digits(range.spec.quantity, *number));
        if ui.small_button(drawn.view.words.say_key(key!("settings-ui-scale-reset"))).clicked() {
            next = Some(1.0);
        }
        next.map(|to| SettingValue::Number(range.spec.held(to)))
    })
    .inner
}

/// A number row stepped by a button each side of its number, as the released window drew the size of the labels of
/// dimensions.
struct Around<'a> {
    row: &'a SettingRow,
    range: &'a RowRange,
    steps: StepWords,
    value: &'a SettingValue,
}

/// The name, a minus, the number, a plus: each button greyed at its end of the range and saying what it does when
/// pointed at.
fn steps_around_row(ui: &mut Ui, around: &Around<'_>, words: &Words) -> Option<SettingValue> {
    let SettingValue::Number(number) = around.value else {
        return None;
    };
    let (least, most) = (around.range.spec.range.min(), around.range.spec.range.max());
    ui.horizontal(|ui| {
        name_cell(ui, &words.say_key(around.row.label), hint_of(around.row, words).as_deref());
        let mut next = None;
        let less = ui.add_enabled(*number > least, egui::Button::new(ph::MINUS));
        if less.on_hover_text(words.say_key(around.steps.less)).clicked() {
            next = Some(number - around.range.step);
        }
        ui.label(words.digits(around.range.spec.quantity, *number));
        let more = ui.add_enabled(*number < most, egui::Button::new(ph::PLUS));
        if more.on_hover_text(words.say_key(around.steps.more)).clicked() {
            next = Some(number + around.range.step);
        }
        next.map(|to| SettingValue::Number(around.range.spec.held(to)))
    })
    .inner
}

/// The fastest a dragged number of the settings moves, per point of the drag: one, as a count moves; a finer step
/// (half a millimetre of the grid) moves by its step. A step of thirty seconds dragged at thirty a point overshot the
/// whole range of the autosave in a flick of the hand.
const DRAG_SPEED: f64 = 1.0;

/// A number row: the number dragged, or typed when clicked, its unit written after it (`180s`, `1 mm`, `15°`, no
/// trailing zeros: a whole millimetre reads `1 mm`, not `1.0 mm`) and a
/// value that means a word written as the word ("all but one" cores). Every number of the settings is set by one
/// gesture, as each of them always was.
fn number_row(ui: &mut Ui, range: &RowRange, value: &SettingValue, drawn: &Drawn<'_, '_>) -> Option<SettingValue> {
    let SettingValue::Number(number) = value else {
        return None;
    };
    let mut shown = *number;
    let changed = ui.add(dragged(&mut shown, range, drawn.view.words)).changed();
    changed.then(|| SettingValue::Number(range.spec.held(shown)))
}

/// The dragged number of a row of `range`: its ends, its speed, the unit of its quantity after it, the word of its
/// special value, and the same words read back from what is typed.
fn dragged<'a>(number: &'a mut f64, range: &RowRange, words: &Words) -> egui::DragValue<'a> {
    let unit = unit_of(range).map(|unit| words.say_key(unit)).unwrap_or_default();
    let quantity = range.spec.quantity;
    let shown_digits = words.clone();
    let special = range.special.map(|special| SpecialShown { at: special.at, word: words.say_key(special.label) });
    let drag = egui::DragValue::new(number)
        .range(range.spec.range.min()..=range.spec.range.max())
        .speed(range.step.min(DRAG_SPEED));
    let drag = match range.spec.number {
        NumberKind::Whole => drag.fixed_decimals(0),
        NumberKind::Real => drag,
    };
    let read_unit = unit.trim().to_owned();
    let read_special = special.clone();
    drag.custom_formatter(move |value, _decimals| match &special {
        Some(special) if (special.at - value).abs() <= tol::VALUE => special.word.clone(),
        Some(_) | None => format!("{}{unit}", shown_digits.digits(quantity, value)),
    })
    .custom_parser(move |text| {
        let text = text.trim();
        if let Some(special) = &read_special
            && text == special.word
        {
            return Some(special.at);
        }
        let number = text.strip_suffix(read_unit.as_str()).unwrap_or(text).trim();
        Formula::parse(number).ok().and_then(|formula| formula.as_literal())
    })
}

/// The unit written after a number of `range`: its own, else its quantity's.
fn unit_of(range: &RowRange) -> Option<Key> {
    range.unit.or_else(|| qymcad_value::unit_key(range.spec.quantity))
}

/// A special value of a number and the word it is shown by.
#[derive(Clone)]
struct SpecialShown {
    at: f64,
    word: String,
}

/// A choice row as it is drawn.
struct ChoiceRow<'a> {
    id: Id,
    items: &'a [ChoiceItem],
    value: &'a SettingValue,
    words: &'a Words,
    look: RowLook,
}

/// A choice row: the variants side by side, or a dropping list of them.
fn choice_row(ui: &mut Ui, row: &ChoiceRow<'_>) -> Option<SettingValue> {
    let SettingValue::Choice(code) = row.value else {
        return None;
    };
    if row.look != RowLook::Dropping {
        let mut picked = None;
        for item in row.items {
            let label = row.words.say_key(item.label);
            let mut shown = ui.selectable_label(item.code == code.as_str(), label);
            if let Some(hint) = item.hint {
                shown = shown.on_hover_text(row.words.say_key(hint));
            }
            if shown.clicked() && item.code != code.as_str() {
                picked = Some(SettingValue::Choice(item.code.to_owned()));
            }
        }
        return picked;
    }
    let labelled: Vec<Labelled<&'static str>> = row
        .items
        .iter()
        .map(|item| Labelled {
            value: item.code,
            label: DisplayName::Made(Phrase::new(item.label)),
            hint: item.hint.map(Phrase::new),
        })
        .collect();
    let current = labelled.iter().map(|item| item.value).find(|known| *known == code.as_str()).unwrap_or_default();
    let list = ChoiceList { id: row.id, current: &current, items: &labelled, words: row.words };
    choice(ui, &list).map(|picked| SettingValue::Choice(picked.to_owned()))
}

/// A switch row: one tick box with the row's name beside it, saying what it does when pointed at.
fn switch_row(ui: &mut Ui, value: &SettingValue, name: &str, hint: Option<&str>) -> Option<SettingValue> {
    let SettingValue::Switch(switched) = value else {
        return None;
    };
    let mut on = *switched == Switched::On;
    let mut answer = ui.checkbox(&mut on, name);
    if let Some(hint) = hint {
        answer = answer.on_hover_text(hint);
    }
    answer.changed().then_some(SettingValue::Switch(if on { Switched::On } else { Switched::Off }))
}

/// A language row: the languages of the catalogue side by side, each by its own name so that it is recognised by
/// whoever does not read the current one, after the way back to the default - the interface's row starts with "Same
/// as the system", the help's with "as the interface". A language is lit only while it is chosen.
fn language_row(ui: &mut Ui, value: &SettingValue, view: &SettingsView<'_>) -> Option<SettingValue> {
    match value {
        SettingValue::Language(current) => interface_language_row(ui, current, view),
        SettingValue::HelpLanguage(current) => help_language_row(ui, current, view),
        SettingValue::Number(_)
        | SettingValue::Choice(_)
        | SettingValue::Switch(_)
        | SettingValue::Resource(_)
        | SettingValue::Icons(_)
        | SettingValue::Places(_)
        | SettingValue::BarSets(_)
        | SettingValue::Hotkeys(_)
        | SettingValue::Adapter(_)
        | SettingValue::Profile(_)
        | SettingValue::Workbench(_) => None,
    }
}

/// The row of the language of the interface: "Same as the system" first, the factory choice and the way back to it
/// once a language was picked, then every language of the catalogue.
fn interface_language_row(ui: &mut Ui, current: &LanguageChoice, view: &SettingsView<'_>) -> Option<SettingValue> {
    let words = view.words;
    let mut picked = None;
    let follow = *current == LanguageChoice::FollowSystem;
    if ui.selectable_label(follow, words.say_key(key!("settings-language-follow"))).clicked() && !follow {
        picked = Some(SettingValue::Language(LanguageChoice::FollowSystem));
    }
    for entry in words.catalogue().languages() {
        let lit = matches!(current, LanguageChoice::Chosen(code) if *code == entry.code);
        if ui.selectable_label(lit, &entry.self_name).clicked() && !lit {
            picked = Some(SettingValue::Language(LanguageChoice::Chosen(entry.code)));
        }
    }
    picked
}

/// The row of the language of the help: "as the interface" first, then the languages the help is written in.
fn help_language_row(ui: &mut Ui, current: &HelpLanguageChoice, view: &SettingsView<'_>) -> Option<SettingValue> {
    let words = view.words;
    let mut picked = None;
    let follow = *current == HelpLanguageChoice::AsInterface;
    if ui.selectable_label(follow, words.say_key(key!("settings-help-lang-follow"))).clicked() && !follow {
        picked = Some(SettingValue::HelpLanguage(HelpLanguageChoice::AsInterface));
    }
    for entry in words.catalogue().languages().iter().filter(|entry| view.help_languages.contains(&entry.code)) {
        let lit = matches!(current, HelpLanguageChoice::Chosen(code) if *code == entry.code);
        if ui.selectable_label(lit, &entry.self_name).clicked() && !lit {
            picked = Some(SettingValue::HelpLanguage(HelpLanguageChoice::Chosen(entry.code.clone())));
        }
    }
    picked
}

/// The width of the column of the names of rows, points: the controls of a page stand in one column after it, as in
/// the settings of a pro CAD. A name longer than it is cut and said whole on hovering it.
const NAME_COLUMN: f32 = 230.0;

/// THE NAME OF A ROW in the column of names, its hint said on hovering it and marked by a small sign after it.
fn name_cell(ui: &mut Ui, name: &str, hint: Option<&str>) {
    let size = egui::vec2(NAME_COLUMN, ui.spacing().interact_size.y);
    let _cell = ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(NAME_COLUMN);
        let shown = ui.add(egui::Label::new(name).truncate()).on_hover_text(name);
        if let Some(hint) = hint {
            let _hint = shown.on_hover_text(hint);
            let _sign = ui.label(RichText::new(ph::INFO).small().weak()).on_hover_text(hint);
        }
    });
}

/// The hint of a row in the words of the window.
fn hint_of(row: &SettingRow, words: &Words) -> Option<String> {
    row.hint.map(|hint| words.say_key(hint))
}
