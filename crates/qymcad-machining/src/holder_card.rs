//! THE STEPS OF A HOLDER ON A CARD: how many, and of each its height and its diameters at its bottom and its top - the
//! one layout the card of a holder of the library and the card of a cutter show a holder in. The one job owned here:
//! those fields, a field given turned back into the steps, and the card of a holder of a library.

use qymcad_math::Length;
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::ItemCell;
use qymcad_toolpath::{Holder, HolderStep, RecordName};
use qymcad_value::{CountRange, NumberKind, Quantity, ValueSpec, ZeroRule, count_of, count32};

use crate::card_fields::{CardField, CardPart, CardRecord, FirstLibrary, Given, Holds, Numeric};
use crate::tool_parts::{MOST_LENGTH, bounded_spec, field_range};

/// The field of how many steps the holder has.
const STEPS: &str = "steps";
/// The beginning of the field of a size of a step: `step-<n>-<size>`, the lowest step 1.
const STEP: &str = "step-";
/// The diameter a first step is given: the nut of an ER25 collet chuck, 42 mm, the most usual on a small mill.
const FIRST_DIAMETER: f64 = 42.0;
/// The height a first step is given: the nut and the body of an ER25 chuck under its taper, 35 mm.
const FIRST_HEIGHT: f64 = 35.0;

/// A size of a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepSize {
    /// How tall it is.
    Height,
    /// Its diameter at its bottom.
    Bottom,
    /// Its diameter at its top.
    Top,
}

impl StepSize {
    /// Every size, in the order of the card.
    const ALL: [StepSize; 3] = [StepSize::Height, StepSize::Bottom, StepSize::Top];

    /// Its code at the end of the code of a field.
    fn code(self) -> &'static str {
        match self {
            StepSize::Height => "height",
            StepSize::Bottom => "bottom",
            StepSize::Top => "top",
        }
    }

    /// Its caption.
    fn caption(self) -> Key {
        match self {
            StepSize::Height => key!("cam-holder-step-height"),
            StepSize::Bottom => key!("cam-holder-step-bottom"),
            StepSize::Top => key!("cam-holder-step-top"),
        }
    }

    /// Its size of `step`.
    fn of(self, step: HolderStep) -> Length {
        match self {
            StepSize::Height => step.height,
            StepSize::Bottom => step.bottom,
            StepSize::Top => step.top,
        }
    }

    /// `step` with this size `size`.
    fn put(self, step: HolderStep, size: Length) -> HolderStep {
        match self {
            StepSize::Height => HolderStep { height: size, ..step },
            StepSize::Bottom => HolderStep { bottom: size, ..step },
            StepSize::Top => HolderStep { top: size, ..step },
        }
    }
}

/// Whether a card may leave a holder with no step: a cutter may have no holder told, a holder of a library may not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoSteps {
    /// No step is no holder.
    Taken,
    /// A holder has one step at least.
    Refused,
}

impl NoSteps {
    /// The fewest steps taken.
    fn least(self) -> u32 {
        match self {
            NoSteps::Taken => 0,
            NoSteps::Refused => 1,
        }
    }
}

/// Where the fields of the steps stand on a card: the beginning of their codes, and whether no step is taken.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StepsOn {
    /// The beginning of the codes of the fields.
    pub(crate) prefix: &'static str,
    /// Whether no step is taken.
    pub(crate) none: NoSteps,
}

/// THE FIELDS OF `steps` ON A CARD, as `on` places them: how many, then a heading and the three sizes of each step,
/// the lowest first.
pub(crate) fn step_parts(steps: &[HolderStep], on: StepsOn) -> Vec<CardPart> {
    let least = on.none.least();
    let count = ValueSpec {
        quantity: Quantity::Count,
        range: field_range(f64::from(least)..=f64::from(count32(Holder::MOST_STEPS))),
        number: NumberKind::Whole,
        zero: if least == 0 { ZeroRule::Takes } else { ZeroRule::Refused },
    };
    let mut parts =
        vec![number(format!("{}{STEPS}", on.prefix), key!("cam-holder-steps"), number_of(steps.len()), count)];
    let size = bounded_spec(Quantity::Length, MOST_LENGTH);
    for place in 1..=steps.len() {
        let Some(step) = steps.get(place - 1) else { continue };
        parts.push(CardPart::Title(Phrase::new(key!("cam-holder-step")).with("n", Arg::count(place))));
        for one in StepSize::ALL {
            let code = format!("{}{STEP}{place}-{}", on.prefix, one.code());
            parts.push(number(code, one.caption(), one.of(*step).mm, size));
        }
    }
    parts
}

/// THE STEPS `steps` WITH `given` PUT IN THE FIELD `field` OF THE STEPS PLACED BY `on`: as many steps as given - those
/// added copy the top one, or a first one of a usual collet chuck; a size of a step as given. `None` for a field not
/// of the steps or a value not taken; an empty list for no holder.
pub(crate) fn step_changed(steps: &[HolderStep], on: StepsOn, field: &str, given: &Given) -> Option<Vec<HolderStep>> {
    let field = field.strip_prefix(on.prefix)?;
    let value = given.number()?;
    if field == STEPS {
        return count_changed(steps, on.none, value);
    }
    let rest = field.strip_prefix(STEP)?;
    let size = StepSize::ALL.into_iter().find(|one| rest.ends_with(&format!("-{}", one.code())))?;
    let place: usize = rest.strip_suffix(size.code())?.strip_suffix('-')?.parse().ok()?;
    size_changed(steps, StepSized { place, size, value })
}

/// `steps` made `value` many, as many as `none` takes up to the most: those added copy the top one, or a first one of
/// a usual collet chuck.
fn count_changed(steps: &[HolderStep], none: NoSteps, value: f64) -> Option<Vec<HolderStep>> {
    let range = CountRange { min: none.least(), max: count32(Holder::MOST_STEPS) };
    let count = usize::try_from(count_of(value, range)?).ok()?;
    let first = HolderStep {
        height: Length::mm(FIRST_HEIGHT),
        bottom: Length::mm(FIRST_DIAMETER),
        top: Length::mm(FIRST_DIAMETER),
    };
    let top = steps.last().copied().unwrap_or(first);
    let mut changed = steps.to_vec();
    changed.resize(count, top);
    Some(changed)
}

/// A size of a step given: which step from 1, which size, and the value in millimetres.
#[derive(Clone, Copy)]
struct StepSized {
    place: usize,
    size: StepSize,
    value: f64,
}

/// `steps` with the size `sized` given, where the step is one of them and the value above zero up to the most.
fn size_changed(steps: &[HolderStep], sized: StepSized) -> Option<Vec<HolderStep>> {
    let StepSized { place, size, value } = sized;
    if !(value.is_finite() && value > 0.0 && value <= MOST_LENGTH) {
        return None;
    }
    let mut changed = steps.to_vec();
    let at = changed.get_mut(place.checked_sub(1)?)?;
    *at = size.put(*at, Length::mm(value));
    Some(changed)
}

/// `n` as a number of a field.
fn number_of(n: usize) -> f64 {
    f64::from(count32(n))
}

/// A field of a number.
fn number(code: String, caption: Key, value: f64, spec: ValueSpec) -> CardPart {
    CardPart::Field(CardField { code, caption, holds: Holds::Number(Numeric::known(value, spec)) })
}

/// Where the steps of a holder of a library stand on its card.
const OWN_STEPS: StepsOn = StepsOn { prefix: "", none: NoSteps::Refused };

impl CardRecord for Holder {
    const FIRST: FirstLibrary = FirstLibrary { id: "my-holders", name: key!("cam-lib-my-holders") };

    fn parts(&self) -> Vec<CardPart> {
        step_parts(&self.steps, OWN_STEPS)
    }

    fn changed(&self, field: &str, given: &Given) -> Option<Holder> {
        let steps = step_changed(&self.steps, OWN_STEPS, field, given)?;
        Some(Holder { steps, ..self.clone() })
    }

    fn name(&self) -> &RecordName {
        &self.name
    }

    fn named(&self, name: RecordName) -> Holder {
        Holder { name, ..self.clone() }
    }

    const HEADS: &'static [Key] = &[key!("cam-lib-head-steps"), key!("cam-lib-head-size")];

    fn cells(&self) -> Vec<ItemCell> {
        let widest = self.steps.iter().map(|step| step.bottom.mm.max(step.top.mm)).fold(0.0, f64::max);
        let steps = self.steps.len();
        vec![
            ItemCell {
                words: Phrase::new(key!("cam-holder-cell-steps")).with("n", Arg::count(steps)),
                hint: None,
                order: u32::try_from(steps).ok().map(f64::from),
            },
            ItemCell {
                words: Phrase::new(key!("cam-holder-cell-size"))
                    .with("diameter", Arg::length(widest))
                    .with("height", Arg::length(self.height().mm)),
                hint: None,
                order: Some(widest),
            },
        ]
    }

    fn also(&self) -> Option<Phrase> {
        None
    }

    fn taken_by(&self, _tool: &str) -> Option<&'static str> {
        None
    }
}
