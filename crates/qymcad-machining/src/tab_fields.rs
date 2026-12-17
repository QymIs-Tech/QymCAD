//! The tabs of a contour as its tool shows them: the switch "Tabs" on the bar and, once it is on, how many, how wide
//! and how high in the box. The one job owned here: those fields, what a request types in them, and a contour
//! reopened put back in them.

use qymcad_cam::OpTabs;
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_phrase::{Key, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{FieldDefault, FieldKey, Lit, SectionRequest, SlotKey, SwitchKey, ToolSpec, ToolState};
use qymcad_value::{CountRange, Quantity, ValueSpec, count_of};

use crate::cuts::{CutSaid, switched};
use crate::section::typed;
use crate::tool_parts::{
    BoxField, TickWords, bounded_spec, count_spec, put_field, switch_on, tick, with_number, with_switch,
};

/// The switch that leaves tabs along a contour.
const TABS: &str = "tabs";
/// The field of how many tabs stand along each loop.
const COUNT: &str = "tab-count";
/// The field of how wide each is left.
const WIDTH: &str = "tab-width";
/// The field of how high each stands over the bottom.
const HEIGHT: &str = "tab-height";
/// The most tabs along a loop: more is a slip of typing.
const MOST: u16 = 100;
/// The widest and the highest tab, mm.
const MOST_SIZE: f64 = 100.0;

/// A field of the tabs: its code, its words, what it takes and what it first offers.
struct TabField {
    code: &'static str,
    caption: Key,
    value: ValueSpec,
    first: f64,
}

/// The fields of the tabs in the order of the box, holding `tabs`.
fn fields_of(tabs: OpTabs) -> [TabField; 3] {
    let field = |code, caption, value, first| TabField { code, caption, value, first };
    let size = || bounded_spec(Quantity::Length, MOST_SIZE);
    [
        field(COUNT, key!("cam-tab-count"), count_spec(u32::from(MOST)), f64::from(tabs.count)),
        field(WIDTH, key!("cam-tab-width"), size(), tabs.width.mm),
        field(HEIGHT, key!("cam-tab-height"), size(), tabs.height.mm),
    ]
}

/// THE SWITCH AND THE FIELDS OF THE TABS PUT ON `spec`, the fields shown once something is picked in `curves` and the
/// switch is on; each comes back on the next contour as it was last typed.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn put_on(spec: &mut ToolSpec, curves: &SlotKey) -> Result<(), KitFault> {
    let words = TickWords { word: key!("cam-contour-tabs"), hint: key!("cam-contour-tabs-hint") };
    spec.switches.push(tick(&SwitchKey::new(TABS)?, &words));
    for TabField { code, caption, value, first } in fields_of(OpTabs::DEFAULT) {
        let default = FieldDefault::Kept { first };
        put_field(spec, curves, BoxField { code, caption, value, default, when: Some(switch_on(TABS)?) })?;
    }
    Ok(())
}

/// THE TABS `request` ASKS of a contour: as typed, else as offered; `None` with the switch off.
///
/// # Errors
///
/// A value is a formula over names, or a count is no whole number a loop takes.
pub(crate) fn asked(request: &SectionRequest) -> Result<Option<OpTabs>, Refusal> {
    if switched(request, TABS) == Lit::Off {
        return Ok(None);
    }
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    let count = match number(COUNT)? {
        None => OpTabs::DEFAULT.count,
        Some(count) => count_of(count, CountRange { min: 1, max: u32::from(MOST) })
            .and_then(|count| u16::try_from(count).ok())
            .ok_or_else(|| crate::section::told(&CutSaid::NotNumber))?,
    };
    let width = number(WIDTH)?.map_or(OpTabs::DEFAULT.width, Length::mm);
    let height = number(HEIGHT)?.map_or(OpTabs::DEFAULT.height, Length::mm);
    Ok(Some(OpTabs { count, width, height }))
}

/// `state` WITH THE TABS OF A CONTOUR REOPENED: the switch as it stood and the fields holding its tabs.
pub(crate) fn reopened(state: ToolState, tabs: Option<OpTabs>) -> ToolState {
    let state = with_switch(state, TABS, if tabs.is_some() { Lit::On } else { Lit::Off });
    let held = tabs.into_iter().flat_map(fields_of);
    held.fold(state, |state, field| with_number(state, field.code, field.first))
}

/// What the contract types into the field `key`, if it is one of the tabs.
pub(crate) fn typical(key: &FieldKey) -> Option<f64> {
    fields_of(OpTabs::DEFAULT).into_iter().find(|field| field.code == key.as_str()).map(|field| field.first)
}
