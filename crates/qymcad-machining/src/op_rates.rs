//! THE FEEDS AND THE SPEED OF AN OPERATION, typed in the box of its tool: the feed along the cut, the feed down into
//! the material and the speed of the spindle. The one job owned here: the fields, the rates a request names read back
//! and the fields set when an operation is reopened - written once for the cuts, the drilling and the engraving.

use qymcad_cam::{DrillRates, OpRates};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_phrase::{Key, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    Condition, FieldAnchor, FieldDefault, FieldEntry, FieldKey, FieldOrigin, FieldSpec, FieldValue, Naming,
    SectionRequest, Shown, SlotKey, ToolSpec, ToolState,
};
use qymcad_value::Quantity;

use crate::cuts::CutSaid;
use crate::section::typed;
use crate::tool_parts::bounded_spec;

/// The field of the feed along the cut; of a drilling the feed down.
pub(crate) const FEED: &str = "feed";
/// The field of the feed down into the material.
pub(crate) const PLUNGE: &str = "plunge-feed";
/// The field of the speed of the spindle.
pub(crate) const SPINDLE: &str = "spindle";

/// The most a feed takes, mm/min: past the 60 000 of the fastest linear drives of a router.
const MOST_FEED: f64 = 100_000.0;
/// The most a spindle turns, turns per minute: an air turbine of a jeweller's engraver.
const MOST_TURNS: f64 = 200_000.0;

/// One of the three rates, with the number it holds.
struct Rate {
    code: &'static str,
    caption: Key,
    quantity: Quantity,
    most: f64,
    is: f64,
    /// What the contract types: another number than a fresh operation of any kind has.
    typical: f64,
}

/// The rates an operation has, whatever its kind: the rows of its box in their order.
pub(crate) struct Rates(Vec<Rate>);

/// The feed `is`, along the cut or the one of a drilling.
const fn feed(is: f64) -> Rate {
    Rate { code: FEED, caption: key!("cam-feed"), quantity: Quantity::Feed, most: MOST_FEED, is, typical: 750.0 }
}

/// The speed of the spindle `is`.
const fn spindle(is: f64) -> Rate {
    let caption = key!("cam-spindle-speed");
    Rate { code: SPINDLE, caption, quantity: Quantity::Turns, most: MOST_TURNS, is, typical: 12_500.0 }
}

impl From<OpRates> for Rates {
    fn from(rates: OpRates) -> Rates {
        let plunge = Rate { code: PLUNGE, caption: key!("cam-plunge-feed"), typical: 210.0, ..feed(rates.plunge) };
        Rates(vec![feed(rates.cut), plunge, spindle(rates.spindle)])
    }
}

impl From<DrillRates> for Rates {
    fn from(rates: DrillRates) -> Rates {
        Rates(vec![feed(rates.feed), spindle(rates.spindle)])
    }
}

impl Rates {
    /// THE FIELDS OF THE RATES PUT INTO THE BOX OF `spec`, after its own, shown once `slot` is filled: these numbers
    /// the first time, the last typed after.
    ///
    /// # Errors
    ///
    /// A code of a field is no code.
    pub(crate) fn put_on(&self, spec: &mut ToolSpec, slot: &SlotKey) -> Result<(), KitFault> {
        for rate in &self.0 {
            spec.fields.push(FieldSpec {
                key: FieldKey::new(rate.code)?,
                caption: builtin(rate.caption),
                value: FieldValue::Own(bounded_spec(rate.quantity, rate.most)),
                default: FieldDefault::Kept { first: rate.is },
                anchor: FieldAnchor::InBox,
                naming: Naming::Plain,
                shown: Shown::When(Condition::Filled(slot.clone())),
            });
        }
        Ok(())
    }

    /// `state` with these numbers in the fields of the rates: what the reopening of an operation opens on.
    pub(crate) fn reopened(&self, mut state: ToolState) -> ToolState {
        for rate in &self.0 {
            if let Ok(key) = FieldKey::new(rate.code) {
                let entry = FieldEntry::of_input(&ValueInput::Literal(rate.is), FieldOrigin::Reopened);
                state.fields.insert(key, entry);
            }
        }
        state
    }

    /// What the contract of a tool types into the field `key`, if it is one of the rates.
    pub(crate) fn typical(&self, key: &FieldKey) -> Option<f64> {
        self.0.iter().find(|rate| rate.code == key.as_str()).map(|rate| rate.typical)
    }
}

/// THE RATES `request` ASKS of a cut, those of `fresh` where a field is not typed.
///
/// # Errors
///
/// A value is a formula over names.
pub(crate) fn cut_rates(request: &SectionRequest, fresh: OpRates) -> Result<OpRates, Refusal> {
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    Ok(OpRates {
        cut: number(FEED)?.unwrap_or(fresh.cut),
        plunge: number(PLUNGE)?.unwrap_or(fresh.plunge),
        spindle: number(SPINDLE)?.unwrap_or(fresh.spindle),
    })
}

/// THE RATES `request` ASKS of a drilling, those of `fresh` where a field is not typed.
///
/// # Errors
///
/// A value is a formula over names.
pub(crate) fn drill_rates(request: &SectionRequest, fresh: DrillRates) -> Result<DrillRates, Refusal> {
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    Ok(DrillRates { feed: number(FEED)?.unwrap_or(fresh.feed), spindle: number(SPINDLE)?.unwrap_or(fresh.spindle) })
}
