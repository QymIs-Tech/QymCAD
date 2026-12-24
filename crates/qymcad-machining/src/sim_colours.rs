//! WHAT THE STOCK OF A SIMULATION IS COLOURED BY, as its tool shows it: its material, or how it stands against the
//! parts within a tolerance typed beside the choice. The one job owned here: that choice, its field, the legend of its
//! colours and the greatest value of each side; the comparison is of [`qymcad_cam::PartsCompared`].

use std::sync::Arc;

use qymcad_cam::{OffPart, OffParts};
use qymcad_math::Length;
use qymcad_ops::DerivedFacts;
use qymcad_phrase::{Arg, Notice, Phrase, Tone, key};
use qymcad_scheme::Role;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    BoxRow, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSpec, FieldValue, LegendRow, Naming, Outcome, Shown,
    ToolRead, ToolSpec, ToolState, usual,
};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::card_fields::{Choosable, Offered};
use crate::derived::Seen;
use crate::op_choice::OpChoice;
use crate::sim_tiles::Coloured;
use crate::sim_view::{RunShown, compared_seen, off_seen};
use crate::tool_parts::field_range;

/// The field of the tolerance.
const WITHIN: &str = "within";
/// The tolerance until another is typed, mm: what a finish of a router is asked to hold.
const USUAL_WITHIN: f64 = 0.1;
/// The least tolerance taken, mm: under it a height of the grid is rounding.
const LEAST_WITHIN: f64 = 0.01;
/// The greatest tolerance taken, mm: past it a cut into the part of a millimetre would be told as good.
const MOST_WITHIN: f64 = 1.0;

/// What the surface of the stock is coloured by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ColourBy {
    /// Its material.
    Material,
    /// How it stands against the parts.
    Parts,
}

/// THE COLOURS OF THE STOCK, its material until the parts are chosen.
pub(crate) const COLOURS: OpChoice<ColourBy> = OpChoice {
    group: "colours",
    caption: key!("cam-sim-colours"),
    all: &[
        Offered::new(ColourBy::Material, Choosable { code: "material", word: key!("cam-sim-colours-material") }),
        Offered::new(ColourBy::Parts, Choosable { code: "parts", word: key!("cam-sim-colours-parts") }),
    ],
    usual: ColourBy::Material,
};

/// The choice and the field of the tolerance put on the spec of the tool.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn put_on(spec: &mut ToolSpec) -> Result<(), KitFault> {
    spec.modes.push(COLOURS.spec()?);
    spec.fields.push(FieldSpec {
        key: FieldKey::new(WITHIN)?,
        caption: builtin(key!("cam-sim-within")),
        value: FieldValue::Own(ValueSpec {
            quantity: Quantity::Length,
            range: field_range(LEAST_WITHIN..=MOST_WITHIN),
            number: NumberKind::Real,
            zero: ZeroRule::Refused,
        }),
        default: FieldDefault::Number(USUAL_WITHIN),
        anchor: FieldAnchor::InBox,
        naming: Naming::Plain,
        shown: Shown::When(COLOURS.is(ColourBy::Parts)?),
    });
    Ok(())
}

/// The tolerance as the contract of the tool types it: another than the one it opens with.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn typical() -> Result<FieldCase, KitFault> {
    Ok(FieldCase { field: FieldKey::new(WITHIN)?, typical: 0.2, outcome: Outcome::Unchanged })
}

/// The rows of the choice and of its field in the box of the tool of `spec`.
pub(crate) fn rows(spec: &ToolSpec) -> impl Iterator<Item = BoxRow> {
    let field = spec.fields.iter().find(|field| field.key.as_str() == WITHIN).map(|field| BoxRow::of(&field.key));
    [COLOURS.row(spec), field].into_iter().flatten()
}

/// How the stock is coloured now, and what is said of it.
#[derive(Default)]
pub(crate) struct Colouring {
    /// What its surface is coloured by.
    pub(crate) by: Coloured,
    /// What the colours mean.
    pub(crate) legend: Vec<LegendRow>,
    /// The greatest value of each side.
    pub(crate) says: Vec<Notice>,
}

/// THE COLOURS OF THE STOCK OF `shown` AS `state` ASKS THEM: its material, also while the comparison is worked out and
/// for parts with no shape to compare with.
pub(crate) fn colouring(state: &ToolState, read: &ToolRead<'_>, shown: &Arc<RunShown>) -> Colouring {
    if !COLOURS.is(ColourBy::Parts).is_ok_and(|parts| parts.holds(state)) {
        return Colouring::default();
    }
    let typed = FieldKey::new(WITHIN).ok().and_then(|key| usual::field_number(state, &key, read));
    let within = Length::mm(typed.unwrap_or(USUAL_WITHIN).clamp(LEAST_WITHIN, MOST_WITHIN));
    let facts: &dyn DerivedFacts = read.facts;
    match compared_seen(shown, within, facts) {
        // the tool says of itself that a part has no shape
        None => Colouring::default(),
        Some(Seen::Waiting) => Colouring { says: vec![comparing()], ..Colouring::default() },
        Some(Seen::Refused(phrase)) => {
            Colouring { says: vec![Notice { tone: Tone::Refusal, phrase }], ..Colouring::default() }
        }
        Some(Seen::Ready(parts)) => {
            let says = match off_seen(shown, facts) {
                Seen::Ready(off) => greatest(off, within),
                Seen::Waiting => vec![comparing()],
                Seen::Refused(phrase) => vec![Notice { tone: Tone::Refusal, phrase }],
            };
            Colouring { by: Coloured::Compared(parts), legend: legend(within), says }
        }
    }
}

/// The comparison is still being worked out.
fn comparing() -> Notice {
    Notice { tone: Tone::Info, phrase: Phrase::new(key!("cam-sim-comparing")) }
}

/// What the colours mean at the tolerance `within`.
fn legend(within: Length) -> Vec<LegendRow> {
    let row = |colour, says| LegendRow { colour, says: Phrase::new(says).with("within", Arg::length(within.mm)) };
    vec![
        row(Role::MachineLeft, key!("cam-sim-legend-left")),
        row(Role::MachineWithin, key!("cam-sim-legend-within")),
        row(Role::MachineGouge, key!("cam-sim-legend-gouged")),
    ]
}

/// The greatest value of each side at the end of the work, a cut into a part past the tolerance `within` as an error.
fn greatest(off: OffParts, within: Length) -> Vec<Notice> {
    let by = |place: OffPart| Arg::length(place.by.mm);
    let left = off.left.map_or_else(
        || Phrase::new(key!("cam-sim-left-nothing")),
        |place| Phrase::new(key!("cam-sim-left-most")).with("by", by(place)),
    );
    let gouged = off.gouged.map(|place| Notice {
        tone: if place.by.mm > within.mm { Tone::Error } else { Tone::Info },
        phrase: Phrase::new(key!("cam-sim-gouged-most")).with("by", by(place)),
    });
    [Notice { tone: Tone::Info, phrase: left }].into_iter().chain(gouged).collect()
}
