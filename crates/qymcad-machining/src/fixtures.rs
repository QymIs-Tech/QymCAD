//! What a request of the tool "Clamp" asks: the kind of the clamp and its sizes, the copy of a body that is one, the
//! setup it holds the stock of, and where it stands from the middle of the stock, turned. The one job owned here: the
//! codes of the tool's groups, slot and fields, and their reading into a [`Fixture`] - by the tool's preview and by the
//! section, one reading.

use qymcad_cam::{
    BlockSize, BoltSize, CamSection, Fixture, FixtureAt, FixtureShape, FixtureStands, SetupId, StrapSize,
};
use qymcad_doc::Refusal;
use qymcad_math::{Angle, Length, Span3, Vec3};
use qymcad_phrase::{Key, Phrase, Said, Tone, key};
use qymcad_tool::kit::{KitFault, named_choice};
use qymcad_tool::{ChoiceKey, Condition, ModeIs, ModeKey, SectionRequest};

use crate::kept::OwnSection;
use crate::named::{chosen_in, named, picks_in};
use crate::section::{told, typed};

/// The mode group of the kind of the clamp.
pub(crate) const KIND: &str = "fixture-kind";
/// The slot of the copy of a body that is the clamp.
pub(crate) const BODY: &str = "fixture-body";
/// The field of the length of a bar, a jaw or a block: along X before it is turned.
pub(crate) const LENGTH: &str = "fixture-length";
/// Its width: along Y before it is turned.
pub(crate) const WIDTH: &str = "fixture-width";
/// Its height.
pub(crate) const HEIGHT: &str = "fixture-height";
/// The field of the diameter of a bolt: of its head or its nut.
pub(crate) const BOLT: &str = "fixture-bolt";
/// How high a bolt stands over what it stands on.
pub(crate) const BOLT_HEIGHT: &str = "fixture-bolt-height";
/// The group of what the clamp stands on.
pub(crate) const STANDS: &str = "fixture-stands";
/// The field of how high over the bottom of the stock the face it stands on is.
pub(crate) const OVER: &str = "fixture-over";

/// What a clamp stands on as the bar offers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StandsOn {
    /// As its kind stands: a strap on the top of the stock, a body as drawn, the rest on the table.
    ByKind,
    /// The table.
    Table,
    /// The top of the stock.
    Stock,
    /// A face at the height the field says: the top of a copy, of another clamp.
    Face,
}

impl StandsOn {
    /// Every one, in the order of the bar.
    pub(crate) const ALL: [StandsOn; 4] = [StandsOn::ByKind, StandsOn::Table, StandsOn::Stock, StandsOn::Face];

    /// The choice a clamp standing so is reopened with: one standing as drawn reads as its kind.
    pub(crate) fn of(stands: FixtureStands) -> StandsOn {
        match stands {
            FixtureStands::Table => StandsOn::Table,
            FixtureStands::Stock => StandsOn::Stock,
            FixtureStands::Face { .. } => StandsOn::Face,
            FixtureStands::AsDrawn => StandsOn::ByKind,
        }
    }

    /// Its code on the bar.
    pub(crate) fn code(self) -> &'static str {
        match self {
            StandsOn::ByKind => "by-kind",
            StandsOn::Table => "table",
            StandsOn::Stock => "stock",
            StandsOn::Face => "face",
        }
    }

    /// Its word on the bar.
    pub(crate) fn word(self) -> Key {
        match self {
            StandsOn::ByKind => key!("cam-fixture-stands-by-kind"),
            StandsOn::Table => key!("cam-fixture-stands-table"),
            StandsOn::Stock => key!("cam-fixture-stands-stock"),
            StandsOn::Face => key!("cam-fixture-stands-face"),
        }
    }

    /// The condition "the clamp stands on this".
    pub(crate) fn chosen(self) -> Result<Condition, KitFault> {
        Ok(Condition::Mode(ModeIs { group: ModeKey::new(STANDS)?, choice: ChoiceKey::new(self.code())? }))
    }

    /// What `request` asks the clamp to stand on: as its kind where it says nothing.
    fn asked(request: &SectionRequest) -> StandsOn {
        let chosen = chosen_in(&request.choices, STANDS).map(|is| is.choice.as_str());
        named_choice(StandsOn::ALL, StandsOn::code, chosen).unwrap_or(StandsOn::ByKind)
    }
}

/// A kind of clamp as the bar offers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FixtureKind {
    /// A strap over the edge of the stock with its bolt.
    Strap,
    /// A jaw of a vise beside the stock.
    ViseJaw,
    /// A block: a stop, a parallel.
    Block,
    /// A bolt of the table.
    Bolt,
    /// The copy of a body brought in.
    Body,
}

impl FixtureKind {
    /// Every kind, in the order of the bar.
    pub(crate) const ALL: [FixtureKind; 5] =
        [FixtureKind::Strap, FixtureKind::ViseJaw, FixtureKind::Block, FixtureKind::Bolt, FixtureKind::Body];

    /// Its code on the bar.
    pub(crate) fn code(self) -> &'static str {
        match self {
            FixtureKind::Strap => "strap",
            FixtureKind::ViseJaw => "vise-jaw",
            FixtureKind::Block => "block",
            FixtureKind::Bolt => "bolt",
            FixtureKind::Body => "body",
        }
    }

    /// Its word on the bar.
    pub(crate) fn word(self) -> Key {
        match self {
            FixtureKind::Strap => key!("cam-fixture-strap"),
            FixtureKind::ViseJaw => key!("cam-fixture-vise-jaw"),
            FixtureKind::Block => key!("cam-fixture-block"),
            FixtureKind::Bolt => key!("cam-fixture-bolt"),
            FixtureKind::Body => key!("cam-fixture-body"),
        }
    }

    /// The kind of `shape`.
    pub(crate) fn of(shape: FixtureShape) -> FixtureKind {
        match shape {
            FixtureShape::Strap(_) => FixtureKind::Strap,
            FixtureShape::ViseJaw(_) => FixtureKind::ViseJaw,
            FixtureShape::Block(_) => FixtureKind::Block,
            FixtureShape::Bolt(_) => FixtureKind::Bolt,
            FixtureShape::Copy(_) => FixtureKind::Body,
        }
    }

    /// The condition "the clamp is of this kind".
    pub(crate) fn chosen(self) -> Result<Condition, KitFault> {
        Ok(Condition::Mode(ModeIs { group: ModeKey::new(KIND)?, choice: ChoiceKey::new(self.code())? }))
    }

    /// What a clamp of the kind stands on: a strap on the top of the stock, the copy of a body where its body stands
    /// in the CAD, the rest on the table.
    fn stands(self) -> FixtureStands {
        match self {
            FixtureKind::Strap => FixtureStands::Stock,
            FixtureKind::Body => FixtureStands::AsDrawn,
            FixtureKind::ViseJaw | FixtureKind::Block | FixtureKind::Bolt => FixtureStands::Table,
        }
    }

    /// THE SHAPE A CLAMP OF THE KIND TAKES FIRST: a strap of 100 x 25 x 12 with an M12 stud and nut of 20 across
    /// standing 30 over it, a jaw of a 150 vise 20 thick and 40 high, a block of 50 x 50 x 20, a bolt of 20 across 30
    /// high - the common sizes of a clamping kit for a table of 14 mm slots. `None` for a body.
    pub(crate) fn first(self) -> Option<FixtureShape> {
        let block = |length, width, height| BlockSize {
            length: Length::mm(length),
            width: Length::mm(width),
            height: Length::mm(height),
        };
        let bolt = BoltSize { diameter: Length::mm(20.0), height: Length::mm(30.0) };
        match self {
            FixtureKind::Strap => Some(FixtureShape::Strap(StrapSize { bar: block(100.0, 25.0, 12.0), bolt })),
            FixtureKind::ViseJaw => Some(FixtureShape::ViseJaw(block(150.0, 20.0, 40.0))),
            FixtureKind::Block => Some(FixtureShape::Block(block(50.0, 50.0, 20.0))),
            FixtureKind::Bolt => Some(FixtureShape::Bolt(bolt)),
            FixtureKind::Body => None,
        }
    }
}

/// The kind `request` chooses, a strap where it chooses none.
pub(crate) fn kind_asked(request: &SectionRequest) -> FixtureKind {
    let chosen = chosen_in(&request.choices, KIND).map(|is| is.choice.as_str());
    named_choice(FixtureKind::ALL, FixtureKind::code, chosen).unwrap_or(FixtureKind::Strap)
}

/// Why a request makes no clamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FixtureSaid {
    /// A size or a place is a formula over names, or no number.
    NotNumber,
    /// The kind is a body and no copy of one is picked.
    NoBody,
    /// No setup is made: a clamp holds the stock of one.
    NoSetup,
}

impl Said for FixtureSaid {
    fn phrase(&self) -> Phrase {
        match self {
            FixtureSaid::NotNumber => Phrase::new(key!("cam-fixture-not-number")),
            FixtureSaid::NoBody => Phrase::new(key!("cam-fixture-ask-body")),
            FixtureSaid::NoSetup => Phrase::new(key!("cam-fixture-no-setup")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FixtureSaid::NotNumber | FixtureSaid::NoBody | FixtureSaid::NoSetup => Tone::Refusal,
        }
    }
}

/// THE CLAMP `request` ASKS of the section `held`: of the kind chosen, of the sizes typed - those it was, or those of
/// the kind first, where none is typed - in the setup chosen, the active one where none is, standing where the place
/// typed puts it. `was` is the clamp the tool was reopened on.
///
/// # Errors
///
/// A number that is a formula over names, a body chosen and no copy picked, no setup.
pub(crate) fn asked(request: &SectionRequest, held: &CamSection, own: &OwnSection) -> Result<Fixture, Refusal> {
    let was = named(request).ok().and_then(|id| held.fixture(id));
    let setup: SetupId = crate::op_setup::asked(request, held)?
        .of_plan(held, was.map(|fixture| fixture.setup))
        .ok_or_else(|| told(&FixtureSaid::NoSetup))?;
    let kind = kind_asked(request);
    let shape = match kind {
        FixtureKind::Body => {
            let picked = picks_in(request, BODY).into_iter().next();
            let copy = picked.and_then(|value| crate::setups::picked_copy(&value, own));
            let kept = was.and_then(|fixture| match fixture.shape {
                FixtureShape::Copy(part) => Some(part),
                FixtureShape::Strap(_) | FixtureShape::ViseJaw(_) | FixtureShape::Block(_) | FixtureShape::Bolt(_) => {
                    None
                }
            });
            FixtureShape::Copy(copy.or(kept).ok_or_else(|| told(&FixtureSaid::NoBody))?)
        }
        FixtureKind::Strap | FixtureKind::ViseJaw | FixtureKind::Block | FixtureKind::Bolt => {
            let first = was.map(|fixture| fixture.shape).filter(|shape| FixtureKind::of(*shape) == kind);
            sized(request, first.or_else(|| kind.first()))?
        }
    };
    // a clamp of another kind than it was stands where the new kind first stands
    let kept = was.filter(|fixture| FixtureKind::of(fixture.shape) == kind).map(|fixture| fixture.at);
    let first = || held.setup(setup).and_then(|kept| held.measured(kept).ok()).map(|laid| first_at(shape, laid.block));
    let at = kept.or_else(first).unwrap_or_default();
    Ok(Fixture { setup, shape, at: at_asked(request, at, kind)? })
}

/// The shape `first`, its sizes as `request` types them.
fn sized(request: &SectionRequest, first: Option<FixtureShape>) -> Result<FixtureShape, Refusal> {
    let size = |field: &str, was: Length| -> Result<Length, Refusal> {
        Ok(typed(request, field, &FixtureSaid::NotNumber)?.map_or(was, Length::mm))
    };
    let block = |was: BlockSize| -> Result<BlockSize, Refusal> {
        Ok(BlockSize {
            length: size(LENGTH, was.length)?,
            width: size(WIDTH, was.width)?,
            height: size(HEIGHT, was.height)?,
        })
    };
    let bolt = |was: BoltSize| -> Result<BoltSize, Refusal> {
        Ok(BoltSize { diameter: size(BOLT, was.diameter)?, height: size(BOLT_HEIGHT, was.height)? })
    };
    match first {
        Some(FixtureShape::Strap(strap)) => {
            Ok(FixtureShape::Strap(StrapSize { bar: block(strap.bar)?, bolt: bolt(strap.bolt)? }))
        }
        Some(FixtureShape::ViseJaw(size)) => Ok(FixtureShape::ViseJaw(block(size)?)),
        Some(FixtureShape::Block(size)) => Ok(FixtureShape::Block(block(size)?)),
        Some(FixtureShape::Bolt(size)) => Ok(FixtureShape::Bolt(bolt(size)?)),
        Some(FixtureShape::Copy(_)) | None => Err(told(&FixtureSaid::NoBody)),
    }
}

/// How far a clamp of the table stands clear of the stock where it is first put: 5 mm, room for a finger and a chip.
const CLEAR: f64 = 5.0;

/// WHERE A CLAMP OF `shape` STANDS FIRST by the stock `block` of its setup, from its middle: a strap over its right
/// edge
/// on its top, a jaw along its front, a block clear of its right side, a bolt clear of its back right corner, a body
/// under its middle - a vise drawn round the stock.
pub(crate) fn first_at(shape: FixtureShape, block: Span3) -> FixtureAt {
    let half = Vec3 { x: (block.max.x - block.min.x) / 2.0, y: (block.max.y - block.min.y) / 2.0, z: 0.0 };
    let kind = FixtureKind::of(shape);
    let place = |x: f64, y: f64| FixtureAt {
        x: Length::mm(x),
        y: Length::mm(y),
        turn: Angle::degrees(0.0),
        stands: kind.stands(),
    };
    match shape {
        FixtureShape::Strap(_) => place(half.x, 0.0),
        FixtureShape::ViseJaw(jaw) => place(0.0, -(half.y + jaw.width.mm / 2.0)),
        FixtureShape::Block(size) => place(half.x + size.length.mm / 2.0 + CLEAR, 0.0),
        FixtureShape::Bolt(bolt) => {
            let off = bolt.diameter.mm / 2.0 + CLEAR;
            place(half.x + off, half.y + off)
        }
        FixtureShape::Copy(_) => place(0.0, 0.0),
    }
}

/// Where `request` asks the clamp to stand, `was` where it does not say; on what the bar chooses - on what the kind
/// `kind` stands on where it chooses that - a face at the height typed, or as high as it was.
fn at_asked(request: &SectionRequest, was: FixtureAt, kind: FixtureKind) -> Result<FixtureAt, Refusal> {
    let on_table = qymcad_cam::TablePlace { x: was.x, y: was.y, turn: was.turn };
    let placed = crate::setups::placed_asked(request, on_table, &FixtureSaid::NotNumber)?;
    let stands = match StandsOn::asked(request) {
        StandsOn::ByKind => kind.stands(),
        StandsOn::Table => FixtureStands::Table,
        StandsOn::Stock => FixtureStands::Stock,
        StandsOn::Face => {
            let high = match was.stands {
                FixtureStands::Face { over } => over,
                FixtureStands::Table | FixtureStands::Stock | FixtureStands::AsDrawn => Length::mm(0.0),
            };
            FixtureStands::Face { over: typed(request, OVER, &FixtureSaid::NotNumber)?.map_or(high, Length::mm) }
        }
    };
    Ok(FixtureAt { x: placed.x, y: placed.y, turn: placed.turn, stands })
}
