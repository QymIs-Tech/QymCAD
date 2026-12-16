//! A setup of the Machining's section as a request names it: the copies picked for its parts, the margins of its stock
//! in its fields, the place of its zero in its mode. The one job owned here: a request on a setup read into the setup
//! it asks ([`qymcad_cam::Setup`]) - the one reading the operations of the section and the preview of the tool "Set
//! up" make; the setup a request changes or removes is named by [`crate::named`].

use qymcad_cam::{
    CamRefusal, Margins, MarginsAsked, PartCopyId, Setup, SetupKit, SetupSide, Stock, StockMaterial, TopCorner, ZeroAt,
};
use qymcad_doc::{ItemRef, Refusal};
use qymcad_math::Length;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::{SectionRequest, ShelfDoor, SlotValue};

use crate::kept::OwnSection;
use crate::laid::copy_of;
use crate::section::{told, typed};
use crate::shelved::{Shelved, chosen_of, shelved, shelved_key};

/// The slot the copies of the parts of a setup are put in.
pub(crate) const PARTS: &str = "parts";
/// The field of the margin on the sides of the stock.
pub(crate) const SIDE: &str = "side";
/// The field of the margin over the top of the stock.
pub(crate) const TOP: &str = "top";
/// The mode group of the place of the zero.
pub(crate) const ZERO: &str = "zero";
/// The mode group of the controller the programs of a setup are written for: its choices are the controllers of the
/// shelf, each by its id.
pub(crate) const CONTROLLER: &str = "controller";
/// The mode group of the machine of a setup: its choices are the machines of the shelf, each by its id, and none.
pub(crate) const MACHINE: &str = "machine";
/// The choice of no machine: the setup is written for the controller chosen, no machine checked.
pub(crate) const NO_MACHINE: &str = "none";
/// The mode group of the material of the stock: its choices are the materials of the libraries of the shelf, and none.
pub(crate) const MATERIAL: &str = "material";
/// The choice of no material: the rates are offered as the last operation had them.
pub(crate) const NO_MATERIAL: &str = "none";
/// The mode group of the side of the parts the setup cuts from.
pub(crate) const FROM: &str = "from";

/// The code of the choice of the side `side`.
pub(crate) fn side_code(side: SetupSide) -> &'static str {
    match side {
        SetupSide::Top => "top",
        SetupSide::Bottom => "bottom",
    }
}

/// Why a request on a setup names nothing the CAM can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetupSaid {
    /// A thing picked for a part is no copy of a part brought in.
    PickNoCopy,
    /// A margin is typed as a formula over names: the tool works it out before it asks.
    MarginNotNumber,
    /// The material chosen stands in no library of the shelf, and the setup keeps no copy of it.
    MaterialGone,
}

impl Said for SetupSaid {
    fn phrase(&self) -> Phrase {
        match self {
            SetupSaid::PickNoCopy => Phrase::new(key!("cam-pick-not-a-copy")),
            SetupSaid::MarginNotNumber => Phrase::new(key!("cam-setup-margin-not-number")),
            SetupSaid::MaterialGone => Phrase::new(key!("cam-setup-material-gone")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SetupSaid::PickNoCopy | SetupSaid::MarginNotNumber | SetupSaid::MaterialGone => Tone::Refusal,
        }
    }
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

/// THE SETUP `request` ASKS of the section `own`, changing `was` - a fresh setup, or the setup the request changes:
/// the parts whose copies it picks, its margins as typed, its zero and its controller as chosen; what the request does
/// not name (the work offset, a margin not typed, a choice not made) stays as `was` holds it.
///
/// # Errors
///
/// A thing picked that is no copy of the section, a margin typed as a formula over names, margins out of their range.
pub(crate) fn asked(request: &SectionRequest, own: &OwnSection, was: &Setup) -> Result<Setup, Refusal> {
    let fresh = Setup { parts: picked_parts(request, own)?, ..was.clone() };
    let Stock::AroundParts(margins) = fresh.stock;
    let side = typed(request, SIDE, &SetupSaid::MarginNotNumber)?.map_or(margins.side(), Length::mm);
    let top = typed(request, TOP, &SetupSaid::MarginNotNumber)?.map_or(margins.top(), Length::mm);
    let margins = Margins::new(MarginsAsked { side, top }).ok_or_else(|| told(&CamRefusal::MarginOutOfRange))?;
    let zero = request
        .choices
        .iter()
        .filter(|chosen| chosen.group.as_str() == ZERO)
        .find_map(|chosen| zero_of(chosen.choice.as_str()))
        .unwrap_or(fresh.zero);
    // with no machine, the controller chosen; the id is kept as chosen: a controller not on the shelf is refused where
    // a program is written for it (`KitSaid::NoController`), as a file of the controller may come back. With a
    // machine the kit stands as the setup keeps it: the section writes the copy of the machine asked
    let kit = if machine_asked(request, &fresh).is_some() {
        fresh.kit.clone()
    } else {
        let controller = request
            .choices
            .iter()
            .filter(|chosen| chosen.group.as_str() == CONTROLLER)
            .find_map(|chosen| qymcad_home::ResourceId::new(chosen.choice.as_str()))
            .unwrap_or_else(|| fresh.kit.controller().clone());
        SetupKit::Unbound { controller }
    };
    let side = request
        .choices
        .iter()
        .filter(|chosen| chosen.group.as_str() == FROM)
        .find_map(|chosen| SetupSide::ALL.into_iter().find(|side| side_code(*side) == chosen.choice.as_str()))
        .unwrap_or(fresh.side);
    Ok(Setup { stock: Stock::AroundParts(margins), zero, kit, side, ..fresh })
}

/// THE MACHINE `request` ASKS the setup be written for, changing `was`: the one chosen, by its id; `None` for no
/// machine; the machine of `was` when no choice is made.
pub(crate) fn machine_asked(request: &SectionRequest, was: &Setup) -> Option<qymcad_home::ResourceId> {
    let chosen = request.choices.iter().find(|chosen| chosen.group.as_str() == MACHINE);
    match chosen {
        Some(chosen) if chosen.choice.as_str() == NO_MACHINE => None,
        Some(chosen) => qymcad_home::ResourceId::new(chosen.choice.as_str()),
        None => was.kit.machine().cloned(),
    }
}

/// A request on the material of a setup, and the setup it changes.
#[derive(Clone, Copy)]
pub(crate) struct MaterialPicked<'a> {
    /// The request.
    pub(crate) request: &'a SectionRequest,
    /// The setup it changes: a fresh one for a setup being made.
    pub(crate) was: &'a Setup,
}

/// THE MATERIAL A SETUP IS ASKED WITH: the one chosen, copied off its library as it stands now; the copy the setup
/// keeps when no library holds it any more; `None` for none chosen; as the setup has it when the request says
/// nothing.
///
/// # Errors
///
/// The material chosen is in no library and the setup keeps no copy of it.
pub(crate) fn material_asked(
    picked: MaterialPicked<'_>,
    shelves: &dyn ShelfDoor,
) -> Result<Option<StockMaterial>, Refusal> {
    let MaterialPicked { request, was } = picked;
    let Some(chosen) = request.choices.iter().find(|chosen| chosen.group.as_str() == MATERIAL) else {
        return Ok(was.material.clone());
    };
    if chosen.choice.as_str() == NO_MATERIAL {
        return Ok(None);
    }
    if let Some(Shelved { from, record, .. }) = chosen_of(shelved(shelves), &chosen.choice) {
        return Ok(Some(StockMaterial { from, record }));
    }
    let kept = was.material.clone().filter(|kept| shelved_key(&kept.from).as_ref() == Some(&chosen.choice));
    kept.map(Some).ok_or_else(|| told(&SetupSaid::MaterialGone))
}

/// The part whose copy `value` picks, when it picks a copy of the section `own`.
pub(crate) fn picked_copy(value: &SlotValue, own: &OwnSection) -> Option<PartCopyId> {
    let SlotValue::Item(Picked { item: ItemRef::Laid(laid), .. }) = value else { return None };
    copy_of(*laid, own)
}

/// The parts whose copies `request` puts in the slot [`PARTS`], each once, in the order picked.
fn picked_parts(request: &SectionRequest, own: &OwnSection) -> Result<Vec<PartCopyId>, Refusal> {
    let mut parts = Vec::new();
    for pick in crate::named::picks_in(request, PARTS) {
        let part = picked_copy(&pick, own).ok_or_else(|| told(&SetupSaid::PickNoCopy))?;
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    Ok(parts)
}
