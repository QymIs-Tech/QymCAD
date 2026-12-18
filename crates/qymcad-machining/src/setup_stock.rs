//! THE STOCK, THE ZERO, THE FACE DOWN AND THE WORK OFFSET OF THE TOOL "SET UP": the groups on the bar, the fields at
//! the arrows on the stock, the slots a click on a copy fills, and what a request of them asks. The one job owned
//! here: those parts of the tool's spec and their reading into a [`qymcad_cam::Setup`] for [`crate::setups::asked`].

use qymcad_cam::{
    Along, BarAxis, BarOwn, BarSizes, BodyStock, BoxPoint, BoxSizes, CamRefusal, FaceDown, FixedBox, Margins,
    MarginsAsked, PartPoint, PartsAt, RestStock, RoundBar, Setup, SetupId, SetupSide, Stock, ZeroAt,
};
use qymcad_doc::{ItemRef, Refusal, TopoKind};
use qymcad_math::{Length, Span3};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    ChoiceKey, Condition, ModeChoice, ModeGroup, ModeIs, ModeKey, Need, Reset, SectionRequest, Shown, SlotKey,
    SlotSpec, SlotValue, SpacePoint, Takes, TakesBefore,
};
use qymcad_toolpath::WorkOffset;

use crate::chain::{ChainRead, copy_drawn};
use crate::laid::copy_of;
use crate::named::{chosen_in, picks_in};
use crate::rim::flat_plane;
use crate::section::{told, typed};
use crate::tool_parts::ChoiceOf;

/// The mode group of the kind of stock.
pub(crate) const STOCK: &str = "stock";
/// The mode group of the axis of a round bar.
pub(crate) const BAR_AXIS: &str = "bar-axis";
/// The mode group of the setup whose rest is the stock: the one just before first, then every setup listed.
pub(crate) const REST_OF: &str = "rest-of";
/// The mode group of the work offset: its choices are the offsets of the controller, by their words.
pub(crate) const OFFSET: &str = "offset";
/// The mode group of the height of a zero on the stock: its top, middle or bottom.
pub(crate) const ZERO_HEIGHT: &str = "zero-height";
/// The field of the margin under the bottom.
pub(crate) const BOTTOM: &str = "bottom";
/// The field of the size of a box of its own along X.
pub(crate) const SIZE_X: &str = "size-x";
/// Along Y.
pub(crate) const SIZE_Y: &str = "size-y";
/// Along Z.
pub(crate) const SIZE_Z: &str = "size-z";
/// The field of how far the bottom of the parts stands over the bottom of a box of its own.
pub(crate) const UNDER: &str = "under";
/// The field of the diameter of a round bar.
pub(crate) const DIAMETER: &str = "diameter";
/// The field of the length of a round bar.
pub(crate) const LENGTH: &str = "length";
/// The slot of the copy brought in as the body of the stock.
pub(crate) const BODY: &str = "stock-body";
/// The slot of the point the zero is picked at.
pub(crate) const ZERO_POINT: &str = "zero-point";
/// The slot of the face the parts are set down on.
pub(crate) const FACE_DOWN: &str = "face-down";
/// The code of the choice of the zero picked on a part.
pub(crate) const ON_PART: &str = "on-part";
/// The code of the side of a face set down.
pub(crate) const ON_FACE: &str = "face";
/// The code of the rest of the setup just before.
const JUST_BEFORE: &str = "just-before";

/// A kind of stock as the bar offers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StockKind {
    /// The box of the parts grown by margins.
    AroundParts,
    /// A box of its own sizes.
    Box,
    /// A round bar.
    Bar,
    /// A body brought in.
    Body,
    /// What a setup before left.
    Rest,
}

impl StockKind {
    /// Every kind, in the order of the bar.
    pub(crate) const ALL: [StockKind; 5] =
        [StockKind::AroundParts, StockKind::Box, StockKind::Bar, StockKind::Body, StockKind::Rest];

    /// Its code on the bar.
    pub(crate) fn code(self) -> &'static str {
        match self {
            StockKind::AroundParts => "around",
            StockKind::Box => "box",
            StockKind::Bar => "bar",
            StockKind::Body => "body",
            StockKind::Rest => "rest",
        }
    }

    /// Its word on the bar.
    pub(crate) fn word(self) -> qymcad_phrase::Key {
        match self {
            StockKind::AroundParts => key!("cam-stock-around"),
            StockKind::Box => key!("cam-stock-box"),
            StockKind::Bar => key!("cam-stock-bar"),
            StockKind::Body => key!("cam-stock-body"),
            StockKind::Rest => key!("cam-stock-rest"),
        }
    }

    /// The kind of `stock`.
    pub(crate) fn of(stock: Stock) -> StockKind {
        match stock {
            Stock::AroundParts(_) => StockKind::AroundParts,
            Stock::Box(_) => StockKind::Box,
            Stock::Bar(_) => StockKind::Bar,
            Stock::Body(_) => StockKind::Body,
            Stock::Rest(_) => StockKind::Rest,
        }
    }

    /// The condition "the stock is of this kind": what shows its fields and its slot alone.
    pub(crate) fn chosen(self) -> Result<Condition, KitFault> {
        Ok(Condition::Mode(ModeIs { group: ModeKey::new(STOCK)?, choice: ChoiceKey::new(self.code())? }))
    }
}

/// The code of the axis of a bar on the bar of the tool.
pub(crate) fn bar_axis_code(axis: BarAxis) -> &'static str {
    match axis {
        BarAxis::Z => "z",
        BarAxis::X => "x",
        BarAxis::Y => "y",
    }
}

/// The code of a place across the top of the stock, by its place along X and along Y.
pub(crate) fn plan_code(point: BoxPoint) -> &'static str {
    match point.y {
        Along::Least => match point.x {
            Along::Least => "front-left",
            Along::Middle => "front",
            Along::Most => "front-right",
        },
        Along::Middle => match point.x {
            Along::Least => "left",
            Along::Middle => "centre",
            Along::Most => "right",
        },
        Along::Most => match point.x {
            Along::Least => "back-left",
            Along::Middle => "back",
            Along::Most => "back-right",
        },
    }
}

/// The word of a place across the top of the stock.
fn plan_word(point: BoxPoint) -> qymcad_phrase::Key {
    match point.y {
        Along::Least => match point.x {
            Along::Least => key!("cam-zero-front-left"),
            Along::Middle => key!("cam-zero-front"),
            Along::Most => key!("cam-zero-front-right"),
        },
        Along::Middle => match point.x {
            Along::Least => key!("cam-zero-left"),
            Along::Middle => key!("cam-zero-centre"),
            Along::Most => key!("cam-zero-right"),
        },
        Along::Most => match point.x {
            Along::Least => key!("cam-zero-back-left"),
            Along::Middle => key!("cam-zero-back"),
            Along::Most => key!("cam-zero-back-right"),
        },
    }
}

/// The code of a height of the zero on the stock.
pub(crate) fn height_code(z: Along) -> &'static str {
    match z {
        Along::Most => "top",
        Along::Middle => "middle",
        Along::Least => "bottom",
    }
}

/// The word of a height of the zero on the stock.
fn height_word(z: Along) -> qymcad_phrase::Key {
    match z {
        Along::Most => key!("cam-zero-top"),
        Along::Middle => key!("cam-zero-middle"),
        Along::Least => key!("cam-zero-bottom"),
    }
}

/// THE WORDS OF THE PLACE OF THE ZERO `zero`, as the bar offers them: its place across the stock and its height, or
/// on a part.
pub(crate) fn zero_words(zero: ZeroAt) -> Vec<qymcad_phrase::Key> {
    match zero {
        ZeroAt::Stock(point) => vec![plan_word(point), height_word(point.z)],
        ZeroAt::Picked(_) => vec![key!("cam-zero-on-part")],
    }
}

/// The places across the top of the stock in the order of the bar: the front row from the left, then the middle, then
/// the back.
fn plan_points() -> impl Iterator<Item = BoxPoint> {
    BoxPoint::all().filter(|point| point.z == Along::Most)
}

/// The code of the place of the zero on the bar: across the top of the stock, or on a part.
pub(crate) fn zero_code(zero: ZeroAt) -> &'static str {
    match zero {
        ZeroAt::Stock(point) => plan_code(point),
        ZeroAt::Picked(_) => ON_PART,
    }
}

/// The code of the choice of the side `side`.
pub(crate) fn side_code(side: SetupSide) -> &'static str {
    match side {
        SetupSide::Top => "top",
        SetupSide::Bottom => "bottom",
        SetupSide::OnFace(_) => ON_FACE,
    }
}

/// A group of the bar of the codes and words `choices`, the first chosen in a fresh take.
pub(crate) fn group_of(group: &str, caption: qymcad_phrase::Key, choices: &[Offer]) -> Result<ModeGroup, KitFault> {
    let listed = choices
        .iter()
        .map(|offer| {
            Ok(ModeChoice { key: ChoiceKey::new(offer.code)?, word: builtin(offer.word), icon: None, hint: None })
        })
        .collect::<Result<Vec<ModeChoice>, KitFault>>()?;
    let first = choices.first().map_or("", |offer| offer.code);
    Ok(ModeGroup {
        caption: Some(builtin(caption)),
        ..ModeGroup::plain(ModeKey::new(group)?, listed, ChoiceKey::new(first)?)
    })
}

/// A choice of a group: its code and its word.
pub(crate) struct Offer {
    /// The code of the choice.
    pub(crate) code: &'static str,
    /// The word of the choice.
    pub(crate) word: qymcad_phrase::Key,
}

/// THE GROUPS OF THE BAR the stock, the zero and the side bring, in their order: the side of the parts (top, bottom, a
/// face set down), the kind of stock and the axis of a bar, the place of the zero and its height.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn groups() -> Result<Vec<ModeGroup>, KitFault> {
    let sides = [
        Offer { code: side_code(SetupSide::Top), word: key!("cam-setup-from-top") },
        Offer { code: side_code(SetupSide::Bottom), word: key!("cam-setup-from-bottom") },
        Offer { code: ON_FACE, word: key!("cam-setup-from-face") },
    ];
    let kinds: Vec<Offer> =
        StockKind::ALL.into_iter().map(|kind| Offer { code: kind.code(), word: kind.word() }).collect();
    let axes = [
        Offer { code: bar_axis_code(BarAxis::Z), word: key!("cam-stock-bar-z") },
        Offer { code: bar_axis_code(BarAxis::X), word: key!("cam-stock-bar-x") },
        Offer { code: bar_axis_code(BarAxis::Y), word: key!("cam-stock-bar-y") },
    ];
    let zeros: Vec<Offer> = plan_points()
        .map(|point| Offer { code: plan_code(point), word: plan_word(point) })
        .chain(std::iter::once(Offer { code: ON_PART, word: key!("cam-zero-on-part") }))
        .collect();
    let heights =
        [Along::Most, Along::Middle, Along::Least].map(|z| Offer { code: height_code(z), word: height_word(z) });
    // the setups and the offsets are listed live, after the first choice the spec holds
    let just_before = [Offer { code: JUST_BEFORE, word: key!("cam-stock-rest-just-before") }];
    let first_offset = [Offer { code: "1", word: key!("cam-setup-offset-first") }];
    let on_stock = Condition::Not(Box::new(zero_on_part()?));
    Ok(vec![
        group_of(crate::setups::FROM, key!("cam-setup-from"), &sides)?,
        group_of(STOCK, key!("cam-setup-stock"), &kinds)?,
        ModeGroup {
            shown: Shown::When(StockKind::Bar.chosen()?),
            ..group_of(BAR_AXIS, key!("cam-stock-bar-axis"), &axes)?
        },
        ModeGroup {
            shown: Shown::When(StockKind::Rest.chosen()?),
            ..group_of(REST_OF, key!("cam-stock-rest-of"), &just_before)?
        },
        group_of(crate::setups::ZERO, key!("cam-setup-zero"), &zeros)?,
        ModeGroup { shown: Shown::When(on_stock), ..group_of(ZERO_HEIGHT, key!("cam-zero-height"), &heights)? },
        group_of(OFFSET, key!("cam-setup-offset"), &first_offset)?,
    ])
}

/// The condition "the zero is picked on a part".
pub(crate) fn zero_on_part() -> Result<Condition, KitFault> {
    Ok(Condition::Mode(ModeIs { group: ModeKey::new(crate::setups::ZERO)?, choice: ChoiceKey::new(ON_PART)? }))
}

/// The condition "the parts are set down on a face".
fn on_face() -> Result<Condition, KitFault> {
    Ok(Condition::Mode(ModeIs { group: ModeKey::new(crate::setups::FROM)?, choice: ChoiceKey::new(ON_FACE)? }))
}

/// A slot of one thing a click on a copy names, asked with `ask`, shown while `shown` holds and taking clicks while it
/// holds and the slot is empty: a slot filled leaves the clicks to the parts.
pub(crate) fn one_slot(
    code: &str,
    ask: qymcad_phrase::Key,
    wants: Vec<WantKind>,
    shown: Condition,
) -> Result<SlotSpec, KitFault> {
    let key = SlotKey::new(code)?;
    let picks = Condition::All(vec![shown.clone(), Condition::Empty(key.clone())]);
    Ok(SlotSpec {
        key,
        ask: builtin(ask),
        readout: builtin(key!("opt-selected-n")),
        wants: Wants { kinds: wants, scope: PickScope::AnyVisible },
        rows: Vec::new(),
        takes: Takes::One,
        // a setup reopened keeps its body, its zero and its face while nothing new is picked
        need: Need::Optional,
        before: TakesBefore::Never,
        reset: Reset::Offered,
        shown: Shown::When(shown),
        picks: Shown::When(picks),
    })
}

/// THE SLOTS the stock, the zero and the side bring, each shown while the bar asks for it, once `parts` are picked: the
/// copy that is the body of the stock; the point of the zero on a copy - a round edge names its centre, a hole, and
/// another edge the end of it nearest the click; the flat face of a copy the parts are set down on. While one of them
/// is asked and empty, a click fills it rather than the parts.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn slots(parts: &SlotKey) -> Result<Vec<SlotSpec>, KitFault> {
    let with_parts = |condition: Condition| Condition::All(vec![Condition::Filled(parts.clone()), condition]);
    // a vertex, an edge or a face of a copy is laid by the Machining: a wish without Laid takes none of them
    let point_on_copy = vec![WantKind::AnyVertex, WantKind::Edge, WantKind::Face, WantKind::Laid];
    Ok(vec![
        one_slot(
            BODY,
            key!("cam-stock-body-ask"),
            vec![WantKind::Body, WantKind::Laid],
            with_parts(StockKind::Body.chosen()?),
        )?,
        one_slot(ZERO_POINT, key!("cam-zero-pick-ask"), point_on_copy, with_parts(zero_on_part()?))?,
        one_slot(FACE_DOWN, key!("cam-setup-face-ask"), vec![WantKind::Face, WantKind::Laid], with_parts(on_face()?))?,
    ])
}

/// THE CONDITION THE PARTS TAKE CLICKS ON: no slot of `slots` asking for its one pick.
pub(crate) fn parts_take(slots: &[SlotSpec]) -> Condition {
    let asking = slots.iter().filter_map(|slot| match &slot.picks {
        Shown::When(condition) => Some(condition.clone()),
        Shown::Always | Shown::ByCommand => None,
    });
    Condition::Not(Box::new(Condition::Any(asking.collect())))
}

/// Why a request names a stock, a zero, a face or an offset the CAM cannot take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StockSaid {
    /// A size typed as a formula over names: the tool works it out before it asks.
    SizeNotNumber,
    /// A size not above zero or past ten metres.
    SizeOutOfRange,
    /// The point picked for the zero is on no copy of the section.
    ZeroNotPoint,
    /// The face picked to set the parts down on is not flat, or is of no copy.
    FaceNotFlat,
    /// No setup stands before this one: there is no rest to take.
    NoSetupBefore,
    /// The copy picked for the body is no copy of the section.
    BodyNoCopy,
}

impl Said for StockSaid {
    fn phrase(&self) -> Phrase {
        match self {
            StockSaid::SizeNotNumber => Phrase::new(key!("cam-stock-size-not-number")),
            StockSaid::SizeOutOfRange => Phrase::new(key!("cam-stock-size-out-of-range")),
            StockSaid::ZeroNotPoint => Phrase::new(key!("cam-zero-not-point")),
            StockSaid::FaceNotFlat => Phrase::new(key!("cam-setup-face-not-flat")),
            StockSaid::NoSetupBefore => Phrase::new(key!("cam-stock-no-setup-before")),
            StockSaid::BodyNoCopy => Phrase::new(key!("cam-pick-not-a-copy")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            StockSaid::SizeNotNumber
            | StockSaid::SizeOutOfRange
            | StockSaid::ZeroNotPoint
            | StockSaid::FaceNotFlat
            | StockSaid::NoSetupBefore
            | StockSaid::BodyNoCopy => Tone::Refusal,
        }
    }
}

/// What the stock, the zero and the side are read against.
#[derive(Clone, Copy)]
pub(crate) struct StockRead<'a> {
    /// The request.
    pub(crate) request: &'a SectionRequest,
    /// The setup it changes: a fresh one for a setup being made.
    pub(crate) was: &'a Setup,
    /// The section and the copies as drawn.
    pub(crate) chain: ChainRead<'a>,
    /// The setup the request changes, `None` for one being made: the rest is of a setup before it.
    pub(crate) changing: Option<SetupId>,
}

impl StockRead<'_> {
    /// The code chosen in `group`, as the request carries it.
    fn chosen(&self, group: &str) -> Option<&str> {
        chosen_in(&self.request.choices, group).map(|chosen| chosen.choice.as_str())
    }

    /// The margin typed in the field `code`, mm; `None` where it is not.
    fn margin(&self, code: &str) -> Result<Option<Length>, Refusal> {
        Ok(typed(self.request, code, &crate::setups::SetupSaid::MarginNotNumber)?.map(Length::mm))
    }

    /// The number typed in the field `code`, mm; `None` where it is not.
    fn number(&self, code: &str) -> Result<Option<Length>, Refusal> {
        Ok(typed(self.request, code, &StockSaid::SizeNotNumber)?.map(Length::mm))
    }
}

/// THE STOCK A REQUEST ASKS of `so_far` - the setup it asks with its stock as it was: of the kind chosen, its numbers
/// as
/// typed; a size of a box or of a bar not typed is the one of the parts grown by the margins of a fresh setup.
///
/// # Errors
///
/// A number typed as a formula, numbers out of their range, a body picked on no copy, a rest with no setup before.
pub(crate) fn stock_asked(read: StockRead<'_>, so_far: &Setup) -> Result<Stock, Refusal> {
    let kind = read
        .chosen(STOCK)
        .and_then(|code| StockKind::ALL.into_iter().find(|kind| kind.code() == code))
        .unwrap_or(StockKind::of(read.was.stock));
    let margins_was = read.was.stock.margins().unwrap_or(Margins::DEFAULT);
    let margins = || -> Result<Margins, Refusal> {
        let asked = MarginsAsked {
            side: read.margin(crate::setups::SIDE)?.unwrap_or(margins_was.side()),
            top: read.margin(crate::setups::TOP)?.unwrap_or(margins_was.top()),
            bottom: read.margin(BOTTOM)?.unwrap_or(margins_was.bottom()),
        };
        Margins::new(asked).ok_or_else(|| told(&CamRefusal::MarginOutOfRange))
    };
    match kind {
        StockKind::AroundParts => Ok(Stock::AroundParts(margins()?)),
        StockKind::Box => box_asked(read, so_far),
        StockKind::Bar => bar_asked(read, so_far, margins()?),
        StockKind::Body => body_asked(read),
        StockKind::Rest => rest_asked(read),
    }
}

/// The box of the stock of `so_far` were it grown from its parts as `stock` asks, in the axes of the setup; `None`
/// where it does not measure.
fn offered(read: StockRead<'_>, so_far: &Setup, stock: Stock) -> Option<Span3> {
    let probe = Setup { stock, zero: ZeroAt::DEFAULT, ..so_far.clone() };
    read.chain.section.measured(&probe).ok().map(|laid| laid.block)
}

/// A box of its own sizes: each size and the height of the parts in it as typed; a size not typed that of the box of
/// the parts grown by the margins of a fresh setup, and the parts on its bottom.
fn box_asked(read: StockRead<'_>, so_far: &Setup) -> Result<Stock, Refusal> {
    let around = offered(read, so_far, Stock::DEFAULT);
    let size = |code, along: fn(Span3) -> f64| -> Result<Length, Refusal> {
        let offer = around.map(|span| Length::mm(along(span)));
        read.number(code)?.or(offer).ok_or_else(|| told(&StockSaid::SizeNotNumber))
    };
    let sizes = BoxSizes {
        x: size(SIZE_X, |span| span.max.x - span.min.x)?,
        y: size(SIZE_Y, |span| span.max.y - span.min.y)?,
        z: size(SIZE_Z, |span| span.max.z - span.min.z)?,
    };
    let parts_at = PartsAt { over_bottom: read.number(UNDER)?.unwrap_or(Length::mm(0.0)) };
    FixedBox::new(sizes, parts_at).map(Stock::Box).ok_or_else(|| told(&StockSaid::SizeOutOfRange))
}

/// A round bar along the axis chosen: grown from the parts by the margins while its diameter and its length are not
/// typed; of its own sizes once either is, the other the one the parts grown by the margins take.
fn bar_asked(read: StockRead<'_>, so_far: &Setup, margins: Margins) -> Result<Stock, Refusal> {
    let was_axis = match read.was.stock {
        Stock::Bar(bar) => Some(bar.axis()),
        Stock::AroundParts(_) | Stock::Box(_) | Stock::Body(_) | Stock::Rest(_) => None,
    };
    let axis = read
        .chosen(BAR_AXIS)
        .and_then(|code| BarAxis::ALL.into_iter().find(|axis| bar_axis_code(*axis) == code))
        .or(was_axis)
        .unwrap_or(BarAxis::Z);
    let around = RoundBar::new(axis, BarSizes::Around(margins)).ok_or_else(|| told(&StockSaid::SizeOutOfRange))?;
    let diameter = read.number(DIAMETER)?;
    let length = read.number(LENGTH)?;
    if diameter.is_none() && length.is_none() {
        return Ok(Stock::Bar(around));
    }
    let span = offered(read, so_far, Stock::Bar(around)).ok_or_else(|| told(&StockSaid::SizeNotNumber))?;
    let size = span.max - span.min;
    let offer = match axis {
        BarAxis::Z => BarOwn { diameter: Length::mm(size.x), length: Length::mm(size.z) },
        BarAxis::X => BarOwn { diameter: Length::mm(size.z), length: Length::mm(size.x) },
        BarAxis::Y => BarOwn { diameter: Length::mm(size.z), length: Length::mm(size.y) },
    };
    let own = BarOwn { diameter: diameter.unwrap_or(offer.diameter), length: length.unwrap_or(offer.length) };
    RoundBar::new(axis, BarSizes::Own(own)).map(Stock::Bar).ok_or_else(|| told(&StockSaid::SizeOutOfRange))
}

/// The body of the stock: the copy picked in its slot, else the one `was` holds. The section refuses a body that is
/// one of the parts ([`CamRefusal::StockIsPart`]): one check, at the door of the operation.
fn body_asked(read: StockRead<'_>) -> Result<Stock, Refusal> {
    let was = match read.was.stock {
        Stock::Body(body) => Some(body.copy),
        Stock::AroundParts(_) | Stock::Box(_) | Stock::Bar(_) | Stock::Rest(_) => None,
    };
    let picked = picks_in(read.request, BODY).into_iter().next();
    let copy = match picked {
        Some(value) => {
            Some(crate::setups::picked_copy(&value, read.chain.own).ok_or_else(|| told(&StockSaid::BodyNoCopy))?)
        }
        None => was,
    };
    copy.map(|copy| Stock::Body(BodyStock { copy })).ok_or_else(|| told(&StockSaid::BodyNoCopy))
}

/// The rest of the setup chosen; of the one just before the setup in hand where that is chosen.
fn rest_asked(read: StockRead<'_>) -> Result<Stock, Refusal> {
    let before = |id: &SetupId| read.changing.is_none_or(|changing| *id < changing);
    let setups: Vec<SetupId> = read.chain.section.setups().map(|entry| entry.id).filter(before).collect();
    let after = match read.chosen(REST_OF) {
        Some(JUST_BEFORE) | None => match read.was.stock {
            Stock::Rest(rest) if read.chosen(REST_OF).is_none() => Some(rest.after),
            Stock::AroundParts(_) | Stock::Box(_) | Stock::Bar(_) | Stock::Body(_) | Stock::Rest(_) => {
                setups.last().copied()
            }
        },
        Some(code) => {
            setups.iter().copied().find(|id| crate::op_setup::setup_key(*id).is_some_and(|key| key.as_str() == code))
        }
    };
    after.map(|after| Stock::Rest(RestStock { after })).ok_or_else(|| told(&StockSaid::NoSetupBefore))
}

/// THE LIVE CHOICES OF THE REST: the one just before first, then every setup made before the one in hand by its name.
pub(crate) fn rest_choices(
    section: &qymcad_cam::CamSection,
    changing: Option<SetupId>,
) -> Result<qymcad_tool::LiveChoices, KitFault> {
    let first = qymcad_tool::LiveChoice {
        key: ChoiceKey::new(JUST_BEFORE)?,
        name: qymcad_phrase::DisplayName::Made(Phrase::new(key!("cam-stock-rest-just-before"))),
    };
    let setups = section.setups().enumerate().filter(|(_, entry)| changing.is_none_or(|id| entry.id < id)).filter_map(
        |(place, entry)| {
            Some(qymcad_tool::LiveChoice {
                key: crate::op_setup::setup_key(entry.id)?,
                name: qymcad_phrase::DisplayName::Made(crate::named::setup_name(place, entry.setup)),
            })
        },
    );
    Ok(qymcad_tool::LiveChoices::keeping(ModeKey::new(REST_OF)?, std::iter::once(first).chain(setups).collect(), None))
}

/// THE ZERO A REQUEST ASKS: on the stock at the place across its top and the height chosen, or at the point picked on
/// a part; what the request does not name as `was` holds it.
///
/// # Errors
///
/// The point picked is on no copy of the section.
pub(crate) fn zero_asked(read: StockRead<'_>) -> Result<ZeroAt, Refusal> {
    let was = read.was.zero;
    let Some(code) = read.chosen(crate::setups::ZERO) else { return Ok(was) };
    if code == ON_PART {
        let picked = picks_in(read.request, ZERO_POINT).into_iter().next();
        return match picked {
            Some(value) => {
                part_point(&value, read.chain).map(ZeroAt::Picked).ok_or_else(|| told(&StockSaid::ZeroNotPoint))
            }
            None => match was {
                ZeroAt::Picked(point) => Ok(ZeroAt::Picked(point)),
                ZeroAt::Stock(_) => Err(told(&StockSaid::ZeroNotPoint)),
            },
        };
    }
    let was_height = match was {
        ZeroAt::Stock(point) => point.z,
        ZeroAt::Picked(_) => Along::Most,
    };
    let z = read
        .chosen(ZERO_HEIGHT)
        .and_then(|code| Along::ALL.into_iter().find(|z| height_code(*z) == code))
        .unwrap_or(was_height);
    let plan = plan_points().find(|point| plan_code(*point) == code);
    Ok(plan.map_or(was, |point| ZeroAt::Stock(BoxPoint { z, ..point })))
}

/// THE POINT `value` PICKS ON A COPY, in the frame of the copy: a vertex where it stands, the centre of a round edge (a
/// hole), the end of another edge nearest the click, the point clicked on a face - a vertex and a face by the point the
/// click names. `None` for a point on no copy of the
/// section.
fn part_point(value: &SlotValue, read: ChainRead<'_>) -> Option<PartPoint> {
    let SlotValue::Space(SpacePoint { at, on: Some(Picked { item: ItemRef::Laid(laid), sub }), .. }) = value else {
        return None;
    };
    let part = copy_of(*laid, read.own)?;
    let entry = read.section.parts().find(|entry| entry.id == part)?;
    let clicked = entry.part.placed.inverse().point(*at);
    let on_element = sub.and_then(|sub| {
        let drawn = copy_drawn(entry, read).ok()?;
        match sub.kind() {
            TopoKind::Edge => {
                let edge = drawn.built.edges().iter().find(|edge| edge.name == sub.name())?;
                if edge.is_circular() {
                    return Some(edge.axis().origin);
                }
                let nearer =
                    if clicked.distance(edge.start) <= clicked.distance(edge.end) { edge.start } else { edge.end };
                Some(nearer)
            }
            // a vertex is clicked where it stands, and a face where the pointer meets it
            TopoKind::Vertex | TopoKind::Face => None,
        }
    });
    Some(PartPoint { part, at: on_element.unwrap_or(clicked) })
}

/// THE SIDE A REQUEST ASKS: the top, the bottom, or the flat face picked set down; what it does not name as `was`
/// holds.
///
/// # Errors
///
/// The face picked is not flat or is on no copy of the section.
pub(crate) fn side_asked(read: StockRead<'_>) -> Result<SetupSide, Refusal> {
    let was = read.was.side;
    match read.chosen(crate::setups::FROM) {
        None => Ok(was),
        Some(ON_FACE) => match picks_in(read.request, FACE_DOWN).into_iter().next() {
            Some(value) => {
                face_down(&value, read.chain).map(SetupSide::OnFace).ok_or_else(|| told(&StockSaid::FaceNotFlat))
            }
            None => match was {
                SetupSide::OnFace(face) => Ok(SetupSide::OnFace(face)),
                SetupSide::Top | SetupSide::Bottom => Err(told(&StockSaid::FaceNotFlat)),
            },
        },
        Some(code) => Ok(SetupSide::PLAIN.into_iter().find(|side| side_code(*side) == code).unwrap_or(was)),
    }
}

/// The flat face `value` picks on a copy, set down: its outward normal carried to the world.
fn face_down(value: &SlotValue, read: ChainRead<'_>) -> Option<FaceDown> {
    let SlotValue::Item(Picked { item: ItemRef::Laid(laid), sub: Some(sub) }) = value else { return None };
    if sub.kind() != TopoKind::Face {
        return None;
    }
    let part = copy_of(*laid, read.own)?;
    let entry = read.section.parts().find(|entry| entry.id == part)?;
    let drawn = copy_drawn(entry, read).ok()?;
    let body = qymcad_ops::BodyDrawn { built: &drawn.built, lines: &drawn.lines };
    let plane = flat_plane(body, sub.name())?;
    FaceDown::new(part, entry.part.placed.rotation.apply_unit(plane.normal))
}

/// THE WORK OFFSET A REQUEST ASKS: the one chosen (its code is its number, `"1"` for the first), else as `was` holds
/// it. Past the offsets of the controller the program is refused where it is written: a setup made for one controller
/// stays when the machine is changed.
pub(crate) fn offset_asked(request: &SectionRequest, was: WorkOffset) -> WorkOffset {
    chosen_in(&request.choices, OFFSET)
        .and_then(|chosen| chosen.choice.as_str().parse::<u16>().ok())
        .and_then(WorkOffset::new)
        .unwrap_or(was)
}

/// The code of the choice of the offset `offset`: its number.
pub(crate) fn offset_code(offset: WorkOffset) -> String {
    offset.index().to_string()
}

/// THE OFFSETS LISTED ON THE BAR: those of `controller` by its words - `G54` ... and the extended ones past them -
/// and the offset the setup holds, `held`, kept by its number where they do not name it (its controller unread, or a
/// setup made for another): what is kept is not taken from the person, and nothing is offered that no controller names.
pub(crate) fn offset_choices(
    controller: Option<&qymcad_post::Controller>,
    held: WorkOffset,
) -> Result<qymcad_tool::LiveChoices, KitFault> {
    let named = |offset: WorkOffset, name| {
        Some(qymcad_tool::LiveChoice { key: ChoiceKey::new(&offset_code(offset)).ok()?, name })
    };
    let listed = controller
        .map(qymcad_post::Controller::offsets)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|one| named(one.offset, qymcad_phrase::DisplayName::Given(one.word)))
        .collect();
    let kept = named(held, qymcad_phrase::DisplayName::Made(crate::marks::offset_numbered(held)));
    Ok(qymcad_tool::LiveChoices::keeping(ModeKey::new(OFFSET)?, listed, kept))
}

/// THE CHOICES OF THE BAR THAT ASK `setup` as it is: its side, its kind of stock, the axis of its bar and the setup of
/// its rest, the place and the height of its zero, its work offset - what a setup reopened puts back.
pub(crate) fn chosen_of(setup: &Setup) -> Vec<ModeIs> {
    let mut chosen: Vec<ChoiceOf> = vec![
        ChoiceOf::of(crate::setups::FROM, side_code(setup.side)),
        ChoiceOf::of(STOCK, StockKind::of(setup.stock).code()),
        ChoiceOf::of(crate::setups::ZERO, zero_code(setup.zero)),
        ChoiceOf { group: OFFSET, code: offset_code(setup.offset) },
    ];
    match setup.stock {
        Stock::Bar(bar) => chosen.push(ChoiceOf::of(BAR_AXIS, bar_axis_code(bar.axis()))),
        Stock::Rest(rest) => {
            let key = crate::op_setup::setup_key(rest.after).map(|key| key.as_str().to_owned());
            chosen.extend(key.map(|choice| ChoiceOf { group: REST_OF, code: choice }));
        }
        Stock::AroundParts(_) | Stock::Box(_) | Stock::Body(_) => {}
    }
    if let ZeroAt::Stock(point) = setup.zero {
        chosen.push(ChoiceOf::of(ZERO_HEIGHT, height_code(point.z)));
    }
    chosen.into_iter().filter_map(|one| one.mode().ok()).collect()
}

/// THE CHOICES A CONTRACT OF THE TOOL TRIES, each making a setup of one part by one click on it: every place across
/// the top of the stock and every height of the zero, a box of its own, a bar along each axis, the parts turned over.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn building_modes() -> Result<Vec<ModeIs>, KitFault> {
    let zeros = plan_points().map(|point| ChoiceOf::of(crate::setups::ZERO, plan_code(point)));
    let heights = Along::ALL.into_iter().map(|z| ChoiceOf::of(ZERO_HEIGHT, height_code(z)));
    let kinds = [StockKind::Box, StockKind::Bar].into_iter().map(|kind| ChoiceOf::of(STOCK, kind.code()));
    let axes = BarAxis::ALL.into_iter().map(|axis| ChoiceOf::of(BAR_AXIS, bar_axis_code(axis)));
    let bottom = std::iter::once(ChoiceOf::of(crate::setups::FROM, side_code(SetupSide::Bottom)));
    zeros.chain(heights).chain(kinds).chain(axes).chain(bottom).map(|one| one.mode()).collect()
}

/// THE CHOICES THAT ASK A SECOND CLICK, each making a setup of one part by two clicks on its top: the first picks the
/// part, the second names the copy that is the body of the stock, the face the parts are set down on, or the point of
/// the zero on the part.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn second_click_modes() -> Result<Vec<ModeIs>, KitFault> {
    [
        ChoiceOf::of(STOCK, StockKind::Body.code()),
        ChoiceOf::of(crate::setups::FROM, ON_FACE),
        ChoiceOf::of(crate::setups::ZERO, ON_PART),
    ]
    .iter()
    .map(ChoiceOf::mode)
    .collect()
}

/// The mode of a stock left by a setup before: refused on the first setup, which has none before it
/// ([`StockSaid::NoSetupBefore`]).
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn rest_mode() -> Result<ModeIs, KitFault> {
    ChoiceOf::of(STOCK, StockKind::Rest.code()).mode()
}
