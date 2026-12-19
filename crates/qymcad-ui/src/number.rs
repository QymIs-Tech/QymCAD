//! A number with limits and no names to read - a setting, a scale factor - typed through the one value field.
//!
//! Reported behaviour: such numbers were dragged with seventeen sliders of the toolkit and five slides, none of which
//! took a formula, each with its range as a literal beside it and one with a private formula parser of its own. Here
//! a number is the value field with an empty scope: `30*2` is typed as anywhere else, the number is judged by its
//! [`ValueSpec`], and a step button that would leave the range is shown disabled rather than doing nothing.

use std::collections::BTreeMap;

use egui::{RichText, Ui};
use egui_phosphor::regular as ph;
use qymcad_doc::{ValueInput, ValueRefusal};
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, key};
use qymcad_scheme::Palette;
use qymcad_tool::NumberEmpty;
use qymcad_value::{Formula, Ident, ValueSpec};
use qymcad_words::Words;

use crate::field::{Completion, FieldContext, FieldEvent, FieldState, Focus, Judged, expr_field};
use crate::icon::{ButtonIcon, ButtonState, ButtonTip, IconButton, icon_button};

/// The step of a number's buttons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// No step buttons.
    None,
    /// Buttons that take this much off and add it.
    By(f64),
}

/// What a number field is drawn from.
pub struct NumberView<'a> {
    /// The field's state, owned by the caller.
    pub field: &'a FieldState,
    /// The number as it stands; `None` for one not known, the field empty.
    pub value: Option<f64>,
    /// What the number takes: its quantity, range, whole or real, zero or not.
    pub spec: ValueSpec,
    /// What the field left empty means.
    pub empty: NumberEmpty,
    /// The step of its buttons.
    pub step: Step,
    /// The width of the text box, in points.
    pub width: f32,
    /// The words of the person's language.
    pub words: &'a Words,
    /// The colours of the scheme.
    pub palette: &'a Palette,
}

/// What the person did to a number field.
#[derive(Clone, Debug, PartialEq)]
pub enum NumberEvent {
    /// Nothing that changes the state.
    None,
    /// The field's state changed while typing; the new state.
    Typing(FieldState),
    /// The number is set to this value, judged by the spec.
    Set(f64),
    /// The field was left empty where that is a number not known ([`NumberEmpty::Unknown`]).
    Emptied,
    /// The edit ended and the number stands.
    Cancel,
}

impl NumberEvent {
    /// THE NUMBER GIVEN, if one is, `field` following what was done as it asks: a commit or Esc ends the edit, so the
    /// number held shows again.
    pub fn followed(self, field: &mut FieldState) -> Option<NumberGiven> {
        match self {
            NumberEvent::Typing(next) => {
                *field = next;
                None
            }
            NumberEvent::Set(value) => {
                field.follow(&FieldEvent::Cancel);
                Some(NumberGiven::Number(value))
            }
            NumberEvent::Emptied => {
                field.follow(&FieldEvent::Cancel);
                Some(NumberGiven::Unknown)
            }
            NumberEvent::Cancel => {
                field.follow(&FieldEvent::Cancel);
                None
            }
            NumberEvent::None => None,
        }
    }
}

/// What a number field gave when its edit ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberGiven {
    /// This number.
    Number(f64),
    /// No number: the field left empty where that is a number not known.
    Unknown,
}

impl NumberGiven {
    /// The number given; `None` for none.
    #[must_use]
    pub fn number(self) -> Option<f64> {
        match self {
            NumberGiven::Number(value) => Some(value),
            NumberGiven::Unknown => None,
        }
    }
}

/// The size of the glyph of a button in a box, points: a step of a number field, a held switch (the lock of a
/// freedom), so the glyphs of one box are one size.
pub(crate) const BOX_GLYPH: f32 = 14.0;

/// Draws a number: the value field, the unit of its quantity, and the step buttons. The number is shown in its
/// canonical text ([`Formula::literal`]) in the unit its quantity is shown in (per cent for a share), and a commit is
/// judged again by the spec before it is answered as a number.
pub fn number_field(ui: &mut Ui, view: &NumberView<'_>) -> NumberEvent {
    let spec = view.spec;
    let per = qymcad_value::shown_per_stored(spec.quantity);
    let literal = |value: f64| Formula::literal(value * per).map(|formula| formula.text().to_owned());
    let stored = view.value.and_then(literal).unwrap_or_default();
    let empty = view.empty;
    let judge = move |text: &str| judge_number(text, Judging { spec, empty });
    let hint = Phrase::new(key!("f-number-or-expr"));
    let ctx = FieldContext {
        stored: &stored,
        judge: &judge,
        completion: Completion::Not,
        focus: Focus::Waits,
        width: view.width,
        hint: &hint,
        quantity: spec.quantity,
        words: view.words,
        palette: view.palette,
        said: crate::field::SaidAt::UnderField,
    };
    ui.horizontal(|ui| {
        let event = expr_field(ui, view.field, &ctx);
        let unit = view.words.unit(spec.quantity);
        if !unit.is_empty() {
            ui.label(RichText::new(unit).weak());
        }
        // an empty field has nothing to step from, so it shows no step buttons
        let stepped = match view.step {
            Step::By(step) => view.value.and_then(|value| step_buttons(ui, view, Stepping { value, step })),
            Step::None => None,
        };
        match (stepped, event) {
            (Some(value), FieldEvent::None | FieldEvent::Typing(_) | FieldEvent::Cancel | FieldEvent::Escaped) => {
                NumberEvent::Set(value)
            }
            (_, FieldEvent::Commit(text)) => match judge_number(&text, Judging { spec, empty }) {
                Judged::Number(value) => NumberEvent::Set(value),
                Judged::Taken => NumberEvent::Emptied,
                Judged::Refused(_) => NumberEvent::Cancel,
            },
            (None, FieldEvent::None) => NumberEvent::None,
            (None, FieldEvent::Typing(next)) => NumberEvent::Typing(next),
            (None, FieldEvent::Cancel | FieldEvent::Escaped) => NumberEvent::Cancel,
        }
    })
    .inner
}

/// What a number field judges a text by.
#[derive(Clone, Copy)]
struct Judging {
    spec: ValueSpec,
    empty: NumberEmpty,
}

/// The judge of a number: an empty text taken where it is a number not known; else the formula with no names to read,
/// then the spec.
fn judge_number(text: &str, judging: Judging) -> Judged {
    let Judging { spec, empty } = judging;
    if empty == NumberEmpty::Unknown && text.trim().is_empty() {
        return Judged::Taken;
    }
    let nothing: BTreeMap<Ident, f64> = BTreeMap::new();
    let read = ValueInput::of_shown_text(text, spec.quantity).map_err(ValueRefusal::Expr);
    match read.and_then(|input| input.judged(&spec, &nothing)) {
        Ok(value) => Judged::Number(value),
        Err(refusal) => Judged::refused(Notice::of(&refusal)),
    }
}

/// The two step buttons: the number less and more by one step. A button whose number the spec would refuse is
/// disabled, so a press never does nothing silently.
fn step_buttons(ui: &mut Ui, view: &NumberView<'_>, stepping: Stepping) -> Option<f64> {
    let Stepping { value, step } = stepping;
    let buttons = [
        StepButton {
            glyph: ph::MINUS,
            tip: Phrase::new(key!("field-step-down")),
            target: view.spec.judge(value - step).ok(),
        },
        StepButton {
            glyph: ph::PLUS,
            tip: Phrase::new(key!("field-step-up")),
            target: view.spec.judge(value + step).ok(),
        },
    ];
    let mut set = None;
    for step in &buttons {
        let button = IconButton {
            icon: ButtonIcon::Glyph(step.glyph),
            tip: ButtonTip::Words(&step.tip),
            state: ButtonState::Idle,
            size: BOX_GLYPH,
            words: view.words,
        };
        let pressed = ui.add_enabled_ui(step.target.is_some(), |ui| icon_button(ui, &button)).inner;
        if pressed.clicked() {
            set = step.target;
        }
    }
    set
}

/// The number the step buttons step from, and their step.
#[derive(Clone, Copy)]
struct Stepping {
    value: f64,
    step: f64,
}

/// One step button: its glyph, its hover, and the number it sets, none when the spec refuses that number.
struct StepButton {
    glyph: &'static str,
    tip: Phrase,
    target: Option<f64>,
}
