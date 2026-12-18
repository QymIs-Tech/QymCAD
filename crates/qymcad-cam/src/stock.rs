//! The stock of a setup: the box of the parts grown by margins, a box of its own sizes, a round bar, a body of the CAD
//! brought in as a copy, or what a setup before it left. The one job owned here: the kinds of stock, their checks, and
//! the box and the form each lays in the axes of a setup - read by [`CamSection::measured`], the view and the
//! simulation alike.

use qymcad_math::{Length, Point3, Span3, Vec3};
use serde::{Deserialize, Serialize};

use crate::{PartCopyId, SetupId};

#[cfg(doc)]
use crate::CamSection;

/// How far the stock reaches past the parts: one margin on the four sides, one over the top, one under the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Margins {
    side: Length,
    top: Length,
    #[serde(default = "no_margin", skip_serializing_if = "is_no_margin")]
    bottom: Length,
}

/// The margin a file does not say: none.
fn no_margin() -> Length {
    Length::mm(0.0)
}

/// Whether `margin` is none, which a file does not write: a setup of no bottom margin is kept as it always was.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
fn is_no_margin(margin: &Length) -> bool {
    margin.mm == 0.0
}

/// The margins a person asks, before [`Margins::new`] checks them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarginsAsked {
    /// The margin on the four sides.
    pub side: Length,
    /// The margin over the top.
    pub top: Length,
    /// The margin under the bottom: the stock stands that much under the parts.
    pub bottom: Length,
}

impl Margins {
    /// The most a margin of a stock may be: a metre past the parts, past which the box is no stock of these parts but a
    /// typing slip (1000 typed for 10), while no machine is described. The range of the field a margin is typed in.
    pub const MOST: Length = Length::mm(1000.0);

    /// The margins of a fresh setup: 2 mm on the sides, 1 mm over the top and none under the bottom, what a router's
    /// stock is sawn to past the part before it is faced and cut out; the parts rest on the table with it.
    pub const DEFAULT: Margins = Margins { side: Length::mm(2.0), top: Length::mm(1.0), bottom: Length::mm(0.0) };

    /// The margins asked; `None` for a margin below zero, past a metre or not finite.
    #[must_use]
    pub fn new(asked: MarginsAsked) -> Option<Margins> {
        let MarginsAsked { side, top, bottom } = asked;
        let fits = |margin: Length| margin.mm.is_finite() && (0.0..=Margins::MOST.mm).contains(&margin.mm);
        (fits(side) && fits(top) && fits(bottom)).then_some(Margins { side, top, bottom })
    }

    /// The margin on the four sides.
    #[must_use]
    pub fn side(self) -> Length {
        self.side
    }

    /// The margin over the top.
    #[must_use]
    pub fn top(self) -> Length {
        self.top
    }

    /// The margin under the bottom.
    #[must_use]
    pub fn bottom(self) -> Length {
        self.bottom
    }

    /// Whether the margins hold what [`Margins::new`] checks: what a file read must hold.
    pub(crate) fn whole(self) -> bool {
        Margins::new(MarginsAsked { side: self.side, top: self.top, bottom: self.bottom }).is_some()
    }

    /// The box `over` grown by the margins: by the side margin along X and Y either way, by the top margin up and the
    /// bottom margin down.
    fn grown(self, over: Span3) -> Span3 {
        let side = self.side.mm;
        Span3 {
            min: Point3 { x: over.min.x - side, y: over.min.y - side, z: over.min.z - self.bottom.mm },
            max: Point3 { x: over.max.x + side, y: over.max.y + side, z: over.max.z + self.top.mm },
        }
    }
}

/// What the stock of a setup is: each kind of its own, never a switch beside another.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stock {
    /// The box of the parts grown by margins: it follows the parts when one is brought in again.
    AroundParts(Margins),
    /// A box of its own sizes, as a sawn block is bought: the parts stand in it where [`FixedBox::parts_at`] says.
    Box(FixedBox),
    /// A round bar, standing up or lying along X or Y, about the middle of the parts.
    Bar(RoundBar),
    /// A body of the CAD brought in as a copy of its own: a casting, a blank cut before.
    Body(BodyStock),
    /// What a setup before this one leaves of its stock.
    Rest(RestStock),
}

/// The sizes of a box of stock along the axes of the setup.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoxSizes {
    /// Along X.
    pub x: Length,
    /// Along Y.
    pub y: Length,
    /// Along Z.
    pub z: Length,
}

/// WHERE THE PARTS STAND IN A BOX OF STOCK of their own sizes: their box in the middle of it across, and its bottom
/// this far over the bottom of the stock (the top margin is what is left over).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartsAt {
    /// How far the bottom of the parts stands over the bottom of the stock.
    pub over_bottom: Length,
}

/// A box of stock of its own sizes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FixedBox {
    sizes: BoxSizes,
    parts_at: PartsAt,
}

/// Along which axis of the setup a round bar lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BarAxis {
    /// Standing up, along Z: a disc or a bar cut on its end.
    Z,
    /// Lying along X.
    X,
    /// Lying along Y.
    Y,
}

impl BarAxis {
    /// Every axis, standing up first: the order a tool offers them.
    pub const ALL: [BarAxis; 3] = [BarAxis::Z, BarAxis::X, BarAxis::Y];
}

/// A ROUND BAR OF STOCK: its axis and its sizes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoundBar {
    axis: BarAxis,
    sizes: BarSizes,
}

/// How big a round bar is: grown from the parts by margins, or of sizes of its own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum BarSizes {
    /// The least bar round the parts, grown by the side margin across and by the top margin at each end of its axis.
    Around(Margins),
    /// A bar of its own diameter and length, its middle at the middle of the parts.
    Own(BarOwn),
}

/// The diameter and the length of a bar of its own sizes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarOwn {
    /// The diameter.
    pub diameter: Length,
    /// The length along its axis.
    pub length: Length,
}

/// A BODY OF THE CAD AS STOCK: a copy brought in as a part is, which the setup does not machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyStock {
    /// The copy.
    pub copy: PartCopyId,
}

/// THE REST OF A SETUP BEFORE: what its operations leave of its stock, as this setup sees the parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestStock {
    /// The setup it is left by: one made before this one.
    pub after: SetupId,
}

/// Whether `size` is one a side of a stock can be: above zero and no longer than [`FixedBox::MOST`].
fn fits_size(size: Length) -> bool {
    size.mm.is_finite() && size.mm > 0.0 && size.mm <= FixedBox::MOST.mm
}

impl FixedBox {
    /// The longest side a box of stock may have: ten metres, the bed of a gantry mill; past it a typing slip.
    pub const MOST: Length = Length::mm(10_000.0);

    /// The box asked: `None` for a size not above zero or past [`FixedBox::MOST`], or parts that stand off its bottom
    /// by less than zero or past its top.
    #[must_use]
    pub fn new(sizes: BoxSizes, parts_at: PartsAt) -> Option<FixedBox> {
        let BoxSizes { x, y, z } = sizes;
        let over = parts_at.over_bottom.mm;
        (fits_size(x) && fits_size(y) && fits_size(z) && over.is_finite() && (0.0..z.mm).contains(&over))
            .then_some(FixedBox { sizes, parts_at })
    }

    /// Its sizes.
    #[must_use]
    pub fn sizes(self) -> BoxSizes {
        self.sizes
    }

    /// Where the parts stand in it.
    #[must_use]
    pub fn parts_at(self) -> PartsAt {
        self.parts_at
    }

    /// The box round `parts`: their box in its middle across, their bottom `over_bottom` over its bottom.
    fn round(self, parts: Span3) -> Result<Laid, StockFault> {
        let BoxSizes { x, y, z } = self.sizes;
        let middle = parts.centre();
        let bottom = parts.min.z - self.parts_at.over_bottom.mm;
        let span = Span3 {
            min: Point3 { x: middle.x - x.mm / 2.0, y: middle.y - y.mm / 2.0, z: bottom },
            max: Point3 { x: middle.x + x.mm / 2.0, y: middle.y + y.mm / 2.0, z: bottom + z.mm },
        };
        if span.holds(parts) { Ok(Laid { span, form: StockForm::Block }) } else { Err(StockFault::BoxUnderParts) }
    }
}

impl RoundBar {
    /// The bar asked; `None` for a bar of its own sizes not above zero or past [`FixedBox::MOST`], or margins out of
    /// what [`Margins::new`] checks.
    #[must_use]
    pub fn new(axis: BarAxis, sizes: BarSizes) -> Option<RoundBar> {
        let whole = match sizes {
            BarSizes::Around(margins) => margins.whole(),
            BarSizes::Own(own) => fits_size(own.diameter) && fits_size(own.length),
        };
        whole.then_some(RoundBar { axis, sizes })
    }

    /// Its axis.
    #[must_use]
    pub fn axis(self) -> BarAxis {
        self.axis
    }

    /// Its sizes.
    #[must_use]
    pub fn sizes(self) -> BarSizes {
        self.sizes
    }

    /// THE BOX OF THE BAR ROUND `parts`: across its axis the least circle round the corners of their box, grown by the
    /// side margin; along it their length grown by the top margin at each end; a bar standing up keeps the bottom
    /// margin under the parts and the top margin over them.
    fn round(self, parts: Span3) -> Result<Laid, StockFault> {
        let middle = parts.centre();
        let across = Across::of(self.axis, parts.max - parts.min);
        let least = across.square.length();
        let BarOwn { diameter, length } = match self.sizes {
            BarSizes::Around(margins) => BarOwn {
                diameter: Length::mm(least + 2.0 * margins.side().mm),
                length: Length::mm(across.along + 2.0 * margins.top().mm),
            },
            BarSizes::Own(own) if own.diameter.mm >= least && own.length.mm >= across.along => own,
            BarSizes::Own(_) => return Err(StockFault::BarUnderParts),
        };
        let r = diameter.mm / 2.0;
        let half = length.mm / 2.0;
        let span = match self.axis {
            BarAxis::Z => {
                let bottom = match self.sizes {
                    BarSizes::Around(margins) => parts.min.z - margins.bottom().mm,
                    BarSizes::Own(_) => middle.z - half,
                };
                let top = match self.sizes {
                    BarSizes::Around(margins) => parts.max.z + margins.top().mm,
                    BarSizes::Own(_) => middle.z + half,
                };
                Span3 {
                    min: Point3 { x: middle.x - r, y: middle.y - r, z: bottom },
                    max: Point3 { x: middle.x + r, y: middle.y + r, z: top },
                }
            }
            BarAxis::X => Span3 {
                min: Point3 { x: middle.x - half, y: middle.y - r, z: middle.z - r },
                max: Point3 { x: middle.x + half, y: middle.y + r, z: middle.z + r },
            },
            BarAxis::Y => Span3 {
                min: Point3 { x: middle.x - r, y: middle.y - half, z: middle.z - r },
                max: Point3 { x: middle.x + r, y: middle.y + half, z: middle.z + r },
            },
        };
        Ok(Laid { span, form: StockForm::Bar(self.axis) })
    }
}

/// The size of the parts split by the axis of a bar: square to it, and along it.
#[derive(Clone, Copy)]
struct Across {
    /// The size square to the axis, the part along it zero: its length is the diagonal a bar must take in.
    square: Vec3,
    /// The size along the axis.
    along: f64,
}

impl Across {
    /// `size` split by `axis`.
    fn of(axis: BarAxis, size: Vec3) -> Across {
        match axis {
            BarAxis::Z => Across { square: Vec3 { z: 0.0, ..size }, along: size.z },
            BarAxis::X => Across { square: Vec3 { x: 0.0, ..size }, along: size.x },
            BarAxis::Y => Across { square: Vec3 { y: 0.0, ..size }, along: size.y },
        }
    }
}

/// THE FORM OF A STOCK in the axes of the setup, beside its box: what the view draws and the simulation lays. A body
/// and a rest are laid from what the section does not hold (the triangles of a copy, the run of a setup before) and
/// carry here only whose they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockForm {
    /// The box itself.
    Block,
    /// A round bar: its axis through the middle of the box, as wide as the box across it.
    Bar(BarAxis),
    /// A body: the copy, laid from its triangles.
    Body(PartCopyId),
    /// What a setup before left: laid from its run.
    Rest(SetupId),
}

/// Why a stock of its own sizes does not take the parts in. Its words are those of [`crate::CamRefusal::Stock`],
/// which carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockFault {
    /// A box narrower than the parts across, or lower than them over where they stand.
    BoxUnderParts,
    /// A bar narrower than the parts across its axis, or shorter than them along it.
    BarUnderParts,
    /// A body that does not hold the parts: a piece of a part would stand in the air.
    BodyUnderParts,
}

impl StockFault {
    /// The key of the words of the refusal.
    pub(crate) fn key(self) -> qymcad_phrase::Key {
        match self {
            StockFault::BoxUnderParts => qymcad_phrase::key!("cam-setup-box-under-parts"),
            StockFault::BarUnderParts => qymcad_phrase::key!("cam-setup-bar-under-parts"),
            StockFault::BodyUnderParts => qymcad_phrase::key!("cam-setup-body-under-parts"),
        }
    }
}

/// What a measure of a stock is grown from: the box of the parts in the axes of the setup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PartsBox {
    /// The box.
    pub(crate) span: Span3,
}

/// A stock measured: its box and its form, in the axes of the setup before its zero is placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Laid {
    /// The box.
    pub(crate) span: Span3,
    /// The form.
    pub(crate) form: StockForm,
}

impl Stock {
    /// The stock of a fresh setup: the parts grown by the first margins.
    pub const DEFAULT: Stock = Stock::AroundParts(Margins::DEFAULT);

    /// THE BOX AND THE FORM OF THE STOCK OVER `parts`, as far as the parts alone tell: whole for the kinds grown from
    /// them; for a body and a rest the box of the parts, which the section grows by what it holds of them.
    pub(crate) fn over(self, parts: PartsBox) -> Result<Laid, StockFault> {
        let over = parts.span;
        match self {
            Stock::AroundParts(margins) => Ok(Laid { span: margins.grown(over), form: StockForm::Block }),
            Stock::Box(fixed) => fixed.round(over),
            Stock::Bar(bar) => bar.round(over),
            Stock::Body(body) => Ok(Laid { span: over, form: StockForm::Body(body.copy) }),
            Stock::Rest(rest) => Ok(Laid { span: over, form: StockForm::Rest(rest.after) }),
        }
    }

    /// Whether its numbers hold what their makers check: what a file read must hold.
    pub(crate) fn whole(self) -> bool {
        match self {
            Stock::AroundParts(margins) => margins.whole(),
            Stock::Box(fixed) => FixedBox::new(fixed.sizes, fixed.parts_at).is_some(),
            Stock::Bar(bar) => RoundBar::new(bar.axis, bar.sizes).is_some(),
            Stock::Body(_) | Stock::Rest(_) => true,
        }
    }

    /// The margins it is grown by, where it is grown by margins: what the fields of the margins of a tool show.
    #[must_use]
    pub fn margins(self) -> Option<Margins> {
        match self {
            Stock::AroundParts(margins) | Stock::Bar(RoundBar { sizes: BarSizes::Around(margins), .. }) => {
                Some(margins)
            }
            Stock::Box(_) | Stock::Bar(RoundBar { sizes: BarSizes::Own(_), .. }) | Stock::Body(_) | Stock::Rest(_) => {
                None
            }
        }
    }
}
