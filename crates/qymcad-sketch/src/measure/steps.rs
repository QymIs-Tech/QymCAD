//! THE WORDS OF THE STEPS OF A DIMENSION TOOL on its plate, as the released status line said them after each pick
//! (`dim_click_inner`, `make_between_dim`): the picks that make a dimension say to put its label, or that it stands as a
//! reference when the sketch holds what it measures already; an angle by three points says the angle added; a curve
//! picked by the radius tool says which size is typed. The words of a step stand first, in place of the hint of the
//! take and of the note of a repeat they already tell.

use qymcad_doc::ValueInput;
use qymcad_notice::Notice;
use qymcad_phrase::{Key, Phrase, key};
use qymcad_tool::{Derived, FieldKey, ToolState};

use super::value::repeat_note;
use crate::common::{hint_first, told};

/// Whether the dimension the picks make drives the sketch or stands as a reference: the sketch holds what it measures
/// already, which the plate tells by the note of a repeat ([`repeat_note`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    /// It drives what it measures.
    Driving,
    /// The sketch holds it already: it is laid as a reference.
    Held,
}

impl Standing {
    /// What the plate of `derived` says the dimension is.
    pub(super) fn of(derived: &Derived) -> Standing {
        if derived.says.contains(&repeat_note()) { Standing::Held } else { Standing::Driving }
    }
}

/// The words once two picks make a dimension and its label is not yet put: move the pointer to put it, or that it is a
/// reference, to be put the same way.
pub(super) fn between(standing: Standing) -> Key {
    match standing {
        Standing::Driving => key!("sk-drag-dim-hint"),
        Standing::Held => key!("sk-driven-dim-hint"),
    }
}

/// The plate of a dimension tool: the words of the step, when it has some, first and the note of a repeat gone; else
/// the hint of the take while the tool lays a new dimension.
pub(super) fn plate(step: Option<Phrase>, state: &ToolState, hint: Key, says: Vec<Notice>) -> Vec<Notice> {
    match step {
        Some(words) => {
            std::iter::once(told(words)).chain(says.into_iter().filter(|said| *said != repeat_note())).collect()
        }
        None => hint_first(state, hint, says),
    }
}

/// The number the field `value` of `derived` is offered before anything is typed: what the picks measure.
pub(super) fn offered_number(derived: &Derived, value: &FieldKey) -> Option<f64> {
    derived.defaults.iter().find(|set| set.field == *value).and_then(|set| match set.input {
        ValueInput::Literal(number) => Some(number),
        ValueInput::Formula(_) => None,
    })
}
