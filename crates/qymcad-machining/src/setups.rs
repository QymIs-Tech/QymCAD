//! A setup of the Machining's section as a request names it: the copies picked for its parts, its stock, where it lies
//! on the table in its fields, its zero, its side and its work offset. The one job owned here: a
//! request on a setup read into the setup it asks ([`qymcad_cam::Setup`]) - the one reading the operations of the
//! section and the preview of the tool "Set up" make; the setup a request changes or removes is named by
//! [`crate::named`].

use qymcad_cam::{CamRefusal, PartCopyId, Setup, SetupId, StockMaterial, TablePlace};
use qymcad_doc::{Axis3, ItemRef, Refusal};
use qymcad_math::{Angle, Length};
use qymcad_ops::PlacementField;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::{SectionRequest, ShelfDoor, SlotValue};

use crate::chain::ChainRead;
use crate::kept::OwnSection;
use crate::laid::copy_of;
use crate::named::chosen_in;
use crate::section::{told, typed};
use crate::setup_face::side_asked;
use crate::setup_stock::{StockRead, offset_asked, stock_asked};
use crate::setup_zero::zero_asked;
use crate::shelved::{Shelved, chosen_of, shelved, shelved_key};
use crate::tool_parts::in_degrees;

/// The slot the copies of the parts of a setup are put in.
pub(crate) const PARTS: &str = "parts";
/// The field of the margin on the sides of the stock.
pub(crate) const SIDE: &str = "side";
/// The field of the margin over the top of the stock.
pub(crate) const TOP: &str = "top";
/// The mode group of the place of the zero.
pub(crate) const ZERO: &str = "zero";
/// The mode group of the material of the stock: its choices are the materials of the libraries of the shelf, and none.
pub(crate) const MATERIAL: &str = "material";
/// The choice of no material: the rates are offered as the last operation had them.
pub(crate) const NO_MATERIAL: &str = "none";
/// The mode group of the side of the parts the setup cuts from.
pub(crate) const FROM: &str = "from";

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

/// What a request on a setup is read against: the section and the copies as drawn, and the setup it changes.
#[derive(Clone, Copy)]
pub(crate) struct SetupRead<'a> {
    /// The section and the copies as drawn.
    pub(crate) chain: ChainRead<'a>,
    /// The setup it changes: a fresh one for a setup being made.
    pub(crate) was: &'a Setup,
    /// The id of the setup it changes; `None` for one being made.
    pub(crate) changing: Option<SetupId>,
}

/// THE SETUP `request` ASKS, changing `read.was` - a fresh setup, or the setup the request changes: the parts whose
/// copies it picks, its stock, its place on the table as typed, its zero, its side and its work offset as chosen and
/// picked ([`crate::setup_stock`]); what the request does not name (a number not typed, a choice not made) stays as
/// `was` holds it.
///
/// # Errors
///
/// A thing picked that is no copy of the section, a number typed as a formula over names, margins or sizes out of
/// their range, a zero or a face picked on nothing it can take.
pub(crate) fn asked(request: &SectionRequest, read: SetupRead<'_>) -> Result<Setup, Refusal> {
    let SetupRead { chain, was, changing } = read;
    let stock_read = StockRead { request, was, chain, changing };
    let so_far = Setup {
        parts: picked_parts(request, PARTS, chain.own)?,
        zero: zero_asked(stock_read)?,
        side: side_asked(stock_read)?,
        offset: offset_asked(request, was.offset),
        zero_height: crate::setup_zero::height_asked(request, was.zero_height),
        place: place_asked(request, was.place)?,
        ..was.clone()
    };
    let stock = stock_asked(stock_read, &so_far)?;
    Ok(Setup { stock, ..so_far })
}

/// Where `request` asks the stock to lie on the table, `was` where it does not say.
fn place_asked(request: &SectionRequest, was: TablePlace) -> Result<TablePlace, Refusal> {
    placed_asked(request, was, &CamRefusal::PlaceOutOfRange)
}

/// WHERE `request` ASKS A THING TO STAND IN THE PLANE OF THE TABLE - along X, along Y and turned about Z, by the fields
/// of a placement - `was` where it does not say; a field that holds no number refused as `said`. The stock of a setup
/// and a clamp are placed by it.
pub(crate) fn placed_asked(request: &SectionRequest, was: TablePlace, said: &dyn Said) -> Result<TablePlace, Refusal> {
    let along = |axis, was: Length| -> Result<Length, Refusal> {
        let field = qymcad_tool::placement_code(PlacementField::Shift(axis));
        Ok(typed(request, field, said)?.map_or(was, Length::mm))
    };
    let turned = qymcad_tool::placement_code(PlacementField::Turn(Axis3::Z));
    let turn = typed(request, turned, said)?.map_or(was.turn, Angle::degrees);
    Ok(TablePlace { x: along(Axis3::X, was.x)?, y: along(Axis3::Y, was.y)?, turn })
}

/// The spec of a number of the place on the table: a length to [`TablePlace::MOST`] either way, an angle to a whole
/// turn either way.
pub(crate) fn place_spec(number: PlacementField) -> qymcad_value::ValueSpec {
    let most = match number {
        PlacementField::Shift(_) => TablePlace::MOST.mm,
        PlacementField::Turn(_) => 360.0,
    };
    qymcad_value::ValueSpec {
        range: crate::tool_parts::field_range(-most..=most),
        ..qymcad_ops::placement_spec(number)
    }
}

/// The number `which` of `place`, as its field shows it: along the table, mm, or the turn on it, deg.
pub(crate) fn place_number(place: TablePlace, which: PlacementField) -> f64 {
    match which {
        PlacementField::Shift(Axis3::X) => place.x.mm,
        PlacementField::Shift(Axis3::Y) => place.y.mm,
        PlacementField::Turn(Axis3::Z) => in_degrees(place.turn),
        PlacementField::Shift(Axis3::Z) | PlacementField::Turn(Axis3::X | Axis3::Y) => 0.0,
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
    let Some(chosen) = chosen_in(&request.choices, MATERIAL) else {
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

/// THE PARTS WHOSE COPIES `request` PUTS IN THE SLOT `slot`, each once, in the order picked; a pick there that is no
/// copy of a part held is refused in words.
pub(crate) fn picked_parts(request: &SectionRequest, slot: &str, own: &OwnSection) -> Result<Vec<PartCopyId>, Refusal> {
    let mut parts = Vec::new();
    for pick in crate::named::picks_in(request, slot) {
        let part = picked_copy(&pick, own).ok_or_else(|| told(&SetupSaid::PickNoCopy))?;
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    Ok(parts)
}
