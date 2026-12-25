//! THE FEEDS AND THE SPEED OF AN OPERATION in the box of its tool: the feed along the cut, the feed down into the
//! material and the speed of the spindle - offered by the program until typed. The one job owned here: the fields, the
//! rates a request names read back, what the program offers in their place - by the cutter's preset or the material of
//! the setup, else as the last operation of the kind had - and the fields set when an operation is reopened - written
//! once for the cuts, the drilling and the engraving.

use qymcad_cam::{
    CutRatesBy, DrillRates, DrillRatesBy, GivenBy, OpRates, OperationKind, RatesAsk, RatesOffered, offered_rates,
};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_phrase::{Key, Notice, Said as _, Tone, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    Condition, FieldAnchor, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, Naming, SectionRequest, Shown,
    SlotKey, ToolSpec, ToolState,
};
use qymcad_value::Quantity;

use crate::chain::ChainRead;
use crate::cuts::{CutSaid, OperationAsked};
use crate::kit::{KitAt, KitFrom, limits_of, machine_of};
use crate::named::OperationSort;
use crate::section::typed;
use crate::tool_parts::{bounded_spec, with_number};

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
    by: GivenBy,
    /// What the contract types: another number than a fresh operation of any kind has.
    typical: f64,
}

/// The rates an operation has, whatever its kind: the rows of its box in their order.
pub(crate) struct Rates(Vec<Rate>);

/// A rate an operation holds and who gave it.
#[derive(Clone, Copy)]
struct Held {
    is: f64,
    by: GivenBy,
}

/// The feed `held`, along the cut or the one of a drilling.
const fn feed(held: Held) -> Rate {
    let Held { is, by } = held;
    Rate { code: FEED, caption: key!("cam-feed"), quantity: Quantity::Feed, most: MOST_FEED, is, by, typical: 750.0 }
}

/// The speed of the spindle `held`.
const fn spindle(held: Held) -> Rate {
    let Held { is, by } = held;
    let caption = key!("cam-spindle-speed");
    Rate { code: SPINDLE, caption, quantity: Quantity::Turns, most: MOST_TURNS, is, by, typical: 12_500.0 }
}

impl From<OpRates> for Rates {
    fn from(rates: OpRates) -> Rates {
        let OpRates { cut, plunge, spindle: turns, by } = rates;
        let down = feed(Held { is: plunge, by: by.plunge });
        let plunge = Rate { code: PLUNGE, caption: key!("cam-plunge-feed"), typical: 210.0, ..down };
        Rates(vec![feed(Held { is: cut, by: by.cut }), plunge, spindle(Held { is: turns, by: by.spindle })])
    }
}

impl From<DrillRates> for Rates {
    fn from(rates: DrillRates) -> Rates {
        let DrillRates { feed: down, spindle: turns, by } = rates;
        Rates(vec![feed(Held { is: down, by: by.feed }), spindle(Held { is: turns, by: by.spindle })])
    }
}

impl From<&OperationKind> for Rates {
    fn from(kind: &OperationKind) -> Rates {
        match kind {
            OperationKind::Contour(record) => Rates::from(record.rates),
            OperationKind::Pocket(record) => Rates::from(record.rates),
            OperationKind::Flats(record) => Rates::from(record.rates),
            OperationKind::Face(record) => Rates::from(record.rates),
            OperationKind::Slot(record) => Rates::from(record.rates),
            OperationKind::Engrave(record) | OperationKind::VCarve(record) => Rates::from(record.rates),
            OperationKind::Chamfer(record) => Rates::from(record.rates),
            OperationKind::Bore(record) => Rates::from(record.rates),
            OperationKind::Thread(record) => Rates::from(record.rates),
            OperationKind::Surface(record) => Rates::from(record.rates),
            OperationKind::Drill(record) => Rates::from(record.rates),
        }
    }
}

impl Rates {
    /// THE FIELDS OF THE RATES PUT INTO THE BOX OF `spec`, after its own, shown once `slot` is filled: each offered by
    /// the program until typed ([`Rates::offered`]), and again once emptied.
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
                default: FieldDefault::Offered,
                anchor: FieldAnchor::InBox,
                naming: Naming::Plain,
                shown: Shown::When(Condition::Filled(slot.clone())),
            });
        }
        Ok(())
    }

    /// `state` with the rates typed in their fields, those the program offers left to it: what the reopening of an
    /// operation opens on.
    pub(crate) fn reopened(&self, state: ToolState) -> ToolState {
        let typed = self.0.iter().filter(|rate| rate.by == GivenBy::Typed);
        typed.fold(state, |state, rate| with_number(state, rate.code, rate.is))
    }

    /// These numbers as the program offers them in their fields: what a field not typed shows.
    pub(crate) fn offered(&self) -> impl Iterator<Item = FieldSet> {
        self.0.iter().filter_map(|rate| {
            Some(FieldSet { field: FieldKey::new(rate.code).ok()?, input: ValueInput::Literal(rate.is) })
        })
    }

    /// What the contract of a tool types into the field `key`, if it is one of the rates.
    pub(crate) fn typical(&self, key: &FieldKey) -> Option<f64> {
        self.0.iter().find(|rate| rate.code == key.as_str()).map(|rate| rate.typical)
    }
}

/// The rate of `field` as `request` types it, else `offered`.
fn rate_asked(request: &SectionRequest, field: &str, offered: f64) -> Result<Held, Refusal> {
    let number = typed(request, field, &CutSaid::NotNumber)?;
    Ok(number.map_or(Held { is: offered, by: GivenBy::Offered }, |is| Held { is, by: GivenBy::Typed }))
}

/// THE RATES `request` ASKS of a cut: the typed ones, and those of `fresh` offered where a field is not typed.
///
/// # Errors
///
/// A value is a formula over names.
fn cut_rates(request: &SectionRequest, fresh: OpRates) -> Result<OpRates, Refusal> {
    let cut = rate_asked(request, FEED, fresh.cut)?;
    let plunge = rate_asked(request, PLUNGE, fresh.plunge)?;
    let turns = rate_asked(request, SPINDLE, fresh.spindle)?;
    let by = CutRatesBy { cut: cut.by, plunge: plunge.by, spindle: turns.by };
    Ok(OpRates { cut: cut.is, plunge: plunge.is, spindle: turns.is, by })
}

/// THE RATES `request` ASKS of a drilling: the typed ones, and those of `fresh` offered where a field is not typed.
///
/// # Errors
///
/// A value is a formula over names.
fn drill_rates(request: &SectionRequest, fresh: DrillRates) -> Result<DrillRates, Refusal> {
    let down = rate_asked(request, FEED, fresh.feed)?;
    let turns = rate_asked(request, SPINDLE, fresh.spindle)?;
    let by = DrillRatesBy { feed: down.by, spindle: turns.by };
    Ok(DrillRates { feed: down.is, spindle: turns.is, by })
}

/// The operation whose rates one of `sort` starts from: the last of the kind in the plan but the one `request`
/// changes - what was typed on one carries to the next.
fn before<'a>(request: &SectionRequest, read: ChainRead<'a>, sort: OperationSort) -> Option<&'a OperationKind> {
    let changed = crate::named::operation_named(request, read.section);
    let others =
        read.section.operations().filter(|entry| changed.is_none_or(|changed| !std::ptr::eq(changed, entry.op)));
    others.map(|entry| &entry.op.kind).filter(|kind| OperationSort::of(kind) == sort).last()
}

/// The rate the operation changed has where the program offered it; where the person typed it and took it out of its
/// field, `other`.
fn kept(own: Held, other: f64) -> f64 {
    match own.by {
        GivenBy::Offered => own.is,
        GivenBy::Typed => other,
    }
}

/// The rates of a cut; none of a drilling.
fn cut_of(kind: &OperationKind) -> Option<OpRates> {
    match kind {
        OperationKind::Contour(record) => Some(record.rates),
        OperationKind::Pocket(record) => Some(record.rates),
        OperationKind::Flats(record) => Some(record.rates),
        OperationKind::Face(record) => Some(record.rates),
        OperationKind::Slot(record) => Some(record.rates),
        OperationKind::Engrave(record) | OperationKind::VCarve(record) => Some(record.rates),
        OperationKind::Chamfer(record) => Some(record.rates),
        OperationKind::Bore(record) => Some(record.rates),
        OperationKind::Thread(record) => Some(record.rates),
        OperationKind::Surface(record) => Some(record.rates),
        OperationKind::Drill(_) => None,
    }
}

/// The rates of a drilling; none of a cut.
fn drill_of(kind: &OperationKind) -> Option<DrillRates> {
    match kind {
        OperationKind::Drill(record) => Some(record.rates),
        OperationKind::Surface(_)
        | OperationKind::Contour(_)
        | OperationKind::Pocket(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Slot(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Chamfer(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_) => None,
    }
}

/// `kind` WITH THE RATES `request` ASKS: typed, else those of the operation before it ([`before`]), else as `kind` has
/// them.
fn started(request: &SectionRequest, read: ChainRead<'_>, kind: OperationKind) -> Result<OperationKind, Refusal> {
    let before = before(request, read, OperationSort::of(&kind));
    let own = crate::named::operation_named(request, read.section).map(|changed| &changed.kind);
    let cut = |fresh: OpRates| {
        let other = before.and_then(cut_of).unwrap_or(fresh);
        let start = own.and_then(cut_of).map_or(other, |own| OpRates {
            cut: kept(Held { is: own.cut, by: own.by.cut }, other.cut),
            plunge: kept(Held { is: own.plunge, by: own.by.plunge }, other.plunge),
            spindle: kept(Held { is: own.spindle, by: own.by.spindle }, other.spindle),
            by: CutRatesBy::OFFERED,
        });
        cut_rates(request, start)
    };
    let drill = |fresh: DrillRates| {
        let other = before.and_then(drill_of).unwrap_or(fresh);
        let start = own.and_then(drill_of).map_or(other, |own| DrillRates {
            feed: kept(Held { is: own.feed, by: own.by.feed }, other.feed),
            spindle: kept(Held { is: own.spindle, by: own.by.spindle }, other.spindle),
            by: DrillRatesBy::OFFERED,
        });
        drill_rates(request, start)
    };
    Ok(match kind {
        OperationKind::Contour(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Contour(record)
        }
        OperationKind::Pocket(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Pocket(record)
        }
        OperationKind::Flats(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Flats(record)
        }
        OperationKind::Face(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Face(record)
        }
        OperationKind::Slot(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Slot(record)
        }
        OperationKind::Engrave(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Engrave(record)
        }
        OperationKind::VCarve(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::VCarve(record)
        }
        OperationKind::Chamfer(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Chamfer(record)
        }
        OperationKind::Surface(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Surface(record)
        }
        OperationKind::Bore(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Bore(record)
        }
        OperationKind::Thread(mut record) => {
            record.rates = cut(record.rates)?;
            OperationKind::Thread(record)
        }
        OperationKind::Drill(mut record) => {
            record.rates = drill(record.rates)?;
            OperationKind::Drill(record)
        }
    })
}

/// `asked` WITH ITS RATES, the last thing read of an operation as they follow its cutter and its passes: typed, else
/// offered by the cutter's own preset or the material of its setup on the machine of it ([`offered_rates`]), else as
/// before; what there is to say of those offered put beside it.
///
/// # Errors
///
/// A rate is typed as a formula over names.
pub(crate) fn rated(
    asked: OperationAsked,
    request: &SectionRequest,
    read: ChainRead<'_>,
) -> Result<OperationAsked, Refusal> {
    let kind = started(request, read, asked.kind)?;
    let setup = read.section.setup(asked.setup);
    let material = setup.and_then(|setup| setup.material.as_ref()).map(|material| &material.record);
    let from = KitFrom { sides: read.doc.section(read.own.code()), shelves: read.shelves, own: read.own };
    let limits = limits_of(machine_of(read.section, KitAt { setup: asked.setup, from }).as_deref());
    let ask = RatesAsk { kind: &kind, cutter: &asked.tool.record, material, limits: &limits };
    let RatesOffered { kind, remarks, refusal } = offered_rates(ask);
    // the operation is made all the same, with the rates of the one before: word of it, no refusal
    let unrated = refusal.map(|refusal| Notice { tone: Tone::Warning, phrase: refusal.phrase() });
    let mut said = asked.said;
    said.extend(unrated.into_iter().chain(remarks.iter().map(|remark| Notice::of(remark))));
    Ok(OperationAsked { kind, said, ..asked })
}
