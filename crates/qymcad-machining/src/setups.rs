//! A setup of the Machining's section as a request names it: the copies picked for its parts, the margins of its stock
//! in its fields, the place of its zero in its mode, the setup changed or removed by the item it is named by. The one
//! job owned here: a request on a setup read into the setup it asks ([`qymcad_cam::Setup`]) and the setup it names -
//! the one reading the operations of the section, the preview of the tool "Set up" and the rows of the plan make.

use qymcad_cam::{CamRefusal, Margins, MarginsAsked, PartCopyId, Setup, SetupId, Stock, TopCorner, ZeroAt};
use qymcad_doc::{ItemRef, LaidKind, LaidRef, Refusal};
use qymcad_math::Length;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::{SectionCode, SectionRequest, SlotValue};

use crate::laid::copy_of;
use crate::section::told;

/// The slot the copies of the parts of a setup are put in.
pub(crate) const PARTS: &str = "parts";
/// The field of the margin on the sides of the stock.
pub(crate) const SIDE: &str = "side";
/// The field of the margin over the top of the stock.
pub(crate) const TOP: &str = "top";
/// The mode group of the place of the zero.
pub(crate) const ZERO: &str = "zero";
/// The slot the setup a request changes or removes is put in.
pub(crate) const SETUP: &str = "setup";
/// The tag a setup is named under as an item of the Machining: it is no copy of the section, so it takes a tag of its
/// own beside the section's.
const SETUP_ITEM: &str = "machining-setup";

/// Why a request on a setup names nothing the CAM can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetupSaid {
    /// A thing picked for a part is no copy of a part brought in.
    PickNoCopy,
    /// A margin is typed as a formula over names: the tool works it out before it asks.
    MarginNotNumber,
    /// No setup is named to change or remove.
    NoSetup,
}

impl Said for SetupSaid {
    fn phrase(&self) -> Phrase {
        match self {
            SetupSaid::PickNoCopy => Phrase::new(key!("cam-pick-not-a-copy")),
            SetupSaid::MarginNotNumber => Phrase::new(key!("cam-setup-margin-not-number")),
            SetupSaid::NoSetup => Phrase::new(key!("cam-no-setup-picked")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SetupSaid::PickNoCopy | SetupSaid::MarginNotNumber | SetupSaid::NoSetup => Tone::Refusal,
        }
    }
}

/// THE ITEM A SETUP IS NAMED BY: what a row of the plan reopens and removes, and what the tool reopened on it holds.
pub(crate) fn setup_item(setup: SetupId) -> LaidRef {
    LaidRef::new(SETUP_ITEM, setup.raw())
}

/// The kind of the items setups are named by: what the tool "Set up" reopens.
pub(crate) fn setup_kind() -> LaidKind {
    LaidKind::of(SETUP_ITEM)
}

/// The setup `item` names, when it names one ([`setup_item`]).
pub(crate) fn setup_of(item: LaidRef) -> Option<SetupId> {
    let setup = SetupId::of_raw(item.raw());
    (item == setup_item(setup)).then_some(setup)
}

/// THE SETUP `request` NAMES in the slot [`SETUP`].
///
/// # Errors
///
/// None is named.
pub(crate) fn named_setup(request: &SectionRequest) -> Result<SetupId, Refusal> {
    let named = |value: &SlotValue| {
        let SlotValue::Item(Picked { item: ItemRef::Laid(laid), .. }) = value else { return None };
        setup_of(*laid)
    };
    let mut puts = request.picks.iter().filter(|put| put.slot.as_str() == SETUP);
    puts.find_map(|put| named(&put.value)).ok_or_else(|| told(&SetupSaid::NoSetup))
}

/// The code of every place of the zero, in the order of [`ZeroAt::ALL`].
pub(crate) fn zero_code(zero: ZeroAt) -> &'static str {
    match zero {
        ZeroAt::TopCorner(TopCorner::FrontLeft) => "front-left",
        ZeroAt::TopCorner(TopCorner::FrontRight) => "front-right",
        ZeroAt::TopCorner(TopCorner::BackLeft) => "back-left",
        ZeroAt::TopCorner(TopCorner::BackRight) => "back-right",
        ZeroAt::TopCentre => "top-centre",
    }
}

/// The place of the zero of the code `code` ([`zero_code`]); `None` for a code of no place.
pub(crate) fn zero_of(code: &str) -> Option<ZeroAt> {
    ZeroAt::ALL.into_iter().find(|zero| zero_code(*zero) == code)
}

/// THE SETUP `request` ASKS of the section `code`, changing `was` - a fresh setup, or the setup the request changes:
/// the parts whose copies it picks, its margins as typed, its zero as chosen; what the request does not name (the work
/// offset, the controller, a margin not typed) stays as `was` holds it.
///
/// # Errors
///
/// A thing picked that is no copy of the section, a margin typed as a formula over names, margins out of their range.
pub(crate) fn asked(request: &SectionRequest, code: &SectionCode, was: &Setup) -> Result<Setup, Refusal> {
    let fresh = Setup { parts: picked_parts(request, code)?, ..was.clone() };
    let Stock::AroundParts(margins) = fresh.stock;
    let side = typed(request, SIDE)?.map_or(margins.side(), Length::mm);
    let top = typed(request, TOP)?.map_or(margins.top(), Length::mm);
    let margins = Margins::new(MarginsAsked { side, top }).ok_or_else(|| told(&CamRefusal::MarginOutOfRange))?;
    let zero = request
        .choices
        .iter()
        .filter(|chosen| chosen.group.as_str() == ZERO)
        .find_map(|chosen| zero_of(chosen.choice.as_str()))
        .unwrap_or(fresh.zero);
    Ok(Setup { stock: Stock::AroundParts(margins), zero, ..fresh })
}

/// The number typed into the field `field`, if the request sets it: a number, or a formula of no name.
fn typed(request: &SectionRequest, field: &str) -> Result<Option<f64>, Refusal> {
    let Some(set) = request.values.iter().find(|set| set.field.as_str() == field) else { return Ok(None) };
    set.input.plain_number().map(Some).ok_or_else(|| told(&SetupSaid::MarginNotNumber))
}

/// The part whose copy `value` picks, when it picks a copy of the section `code`.
pub(crate) fn picked_copy(value: &SlotValue, code: &SectionCode) -> Option<PartCopyId> {
    let SlotValue::Item(Picked { item: ItemRef::Laid(laid), .. }) = value else { return None };
    copy_of(*laid, code)
}

/// The parts whose copies `request` puts in the slot [`PARTS`], each once, in the order picked.
fn picked_parts(request: &SectionRequest, code: &SectionCode) -> Result<Vec<PartCopyId>, Refusal> {
    let mut parts = Vec::new();
    for put in request.picks.iter().filter(|put| put.slot.as_str() == PARTS) {
        let part = picked_copy(&put.value, code).ok_or_else(|| told(&SetupSaid::PickNoCopy))?;
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    Ok(parts)
}
