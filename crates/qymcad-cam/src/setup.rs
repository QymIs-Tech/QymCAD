//! A setup of the Machining: which parts it machines, the stock they are cut from, the work zero of the machine and the
//! controller its programs are written for. The one job owned here: the data of a setup and the one measure of it -
//! the box of its stock grown from the copies of its parts and the point of its zero on that box - read by the check
//! of an operation, the view, a tool's preview and the toolpaths alike.

use qymcad_home::ResourceId;
use qymcad_math::{Length, Point3, Span3};
use qymcad_toolpath::WorkOffset;
use serde::{Deserialize, Serialize};

use crate::{CamRefusal, CamSection, PartCopyId, PartExtent, SetupId};

/// How far the stock reaches past the parts: one margin on the four sides, one over the top. The bottom stands where
/// the lowest part stands: the parts rest on the table and the stock with them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Margins {
    side: Length,
    top: Length,
}

impl Margins {
    /// The most a margin of a stock may be: a metre past the parts, past which the box is no stock of these parts but a
    /// typing slip (1000 typed for 10), while no machine is described. The range of the field a margin is typed in.
    pub const MOST: Length = Length::mm(1000.0);

    /// The margins of a fresh setup: 2 mm on the sides and 1 mm over the top, what a router's stock is sawn to past
    /// the part before it is faced and cut out.
    pub const DEFAULT: Margins = Margins { side: Length::mm(2.0), top: Length::mm(1.0) };

    /// The margins asked; `None` for a margin below zero, past a metre or not finite.
    #[must_use]
    pub fn new(asked: MarginsAsked) -> Option<Margins> {
        let MarginsAsked { side, top } = asked;
        let fits = |margin: Length| margin.mm.is_finite() && (0.0..=Margins::MOST.mm).contains(&margin.mm);
        (fits(side) && fits(top)).then_some(Margins { side, top })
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

    /// Whether the margins hold what [`Margins::new`] checks: what a file read must hold.
    pub(crate) fn whole(self) -> bool {
        Margins::new(MarginsAsked { side: self.side, top: self.top }).is_some()
    }

    /// The box `over` grown by the margins: by the side margin along X and Y either way, by the top margin up.
    fn grown(self, over: Span3) -> Span3 {
        let side = self.side.mm;
        Span3 {
            min: Point3 { x: over.min.x - side, y: over.min.y - side, z: over.min.z },
            max: Point3 { x: over.max.x + side, y: over.max.y + side, z: over.max.z + self.top.mm },
        }
    }
}

/// The margins a person asks, before [`Margins::new`] checks them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarginsAsked {
    /// The margin on the four sides.
    pub side: Length,
    /// The margin over the top.
    pub top: Length,
}

/// What the stock of a setup is. One kind now; a box of a size given, a cylinder and a body of the CAD come as kinds
/// of their own, never as a switch beside this one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stock {
    /// The box of the parts grown by margins: it follows the parts when one is brought in again.
    AroundParts(Margins),
}

/// A corner of the top of the stock, as the front view sees it: the front is the side of least Y, the left the side of
/// least X.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopCorner {
    /// Least X, least Y.
    FrontLeft,
    /// Most X, least Y.
    FrontRight,
    /// Least X, most Y.
    BackLeft,
    /// Most X, most Y.
    BackRight,
}

/// Where the work zero of a setup stands on its stock. Its axes are the axes of the world: one frame per setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ZeroAt {
    /// A corner of the top of the stock.
    TopCorner(TopCorner),
    /// The middle of the top of the stock.
    TopCentre,
}

impl ZeroAt {
    /// Every place, in the order a tool offers them; the first is the zero of a fresh setup: the front left corner of
    /// the top, where a router's operator touches off.
    pub const ALL: [ZeroAt; 5] = [
        ZeroAt::TopCorner(TopCorner::FrontLeft),
        ZeroAt::TopCorner(TopCorner::FrontRight),
        ZeroAt::TopCorner(TopCorner::BackLeft),
        ZeroAt::TopCorner(TopCorner::BackRight),
        ZeroAt::TopCentre,
    ];

    /// The zero of a fresh setup: the front left corner of its top.
    pub const DEFAULT: ZeroAt = ZeroAt::TopCorner(TopCorner::FrontLeft);

    /// The point of the zero on the box `stock`.
    #[must_use]
    pub fn on(self, stock: Span3) -> Point3 {
        let at = |x: f64, y: f64| Point3 { x, y, z: stock.max.z };
        match self {
            ZeroAt::TopCorner(TopCorner::FrontLeft) => at(stock.min.x, stock.min.y),
            ZeroAt::TopCorner(TopCorner::FrontRight) => at(stock.max.x, stock.min.y),
            ZeroAt::TopCorner(TopCorner::BackLeft) => at(stock.min.x, stock.max.y),
            ZeroAt::TopCorner(TopCorner::BackRight) => at(stock.max.x, stock.max.y),
            ZeroAt::TopCentre => {
                let middle = stock.centre();
                at(middle.x, middle.y)
            }
        }
    }
}

/// What a setup is made of: what a tool asks and what the section keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    /// The parts it machines, each once, by id; one at least. Kept in the order of their ids.
    pub parts: Vec<PartCopyId>,
    /// Its stock.
    pub stock: Stock,
    /// Where its zero stands on the stock.
    pub zero: ZeroAt,
    /// The work offset that holds the zero on the machine.
    pub offset: WorkOffset,
    /// The controller its programs are written for, by the id of its description: the post's own id of a controller.
    pub controller: ResourceId,
}

impl Setup {
    /// A fresh setup of `parts`: the default margins, zero, offset and controller.
    #[must_use]
    pub fn of(parts: Vec<PartCopyId>) -> Setup {
        Setup {
            parts,
            stock: Stock::AroundParts(Margins::DEFAULT),
            zero: ZeroAt::DEFAULT,
            offset: WorkOffset::FIRST,
            controller: Setup::first_controller(),
        }
    }

    /// The controller of a fresh setup: GRBL, the controller of the hobby routers, by the id of its built-in
    /// description.
    #[must_use]
    pub fn first_controller() -> ResourceId {
        ResourceId::declared("grbl")
    }

    /// The setup as the section keeps it: its parts in the order of their ids, so the same parts asked in another
    /// order are the same setup.
    pub(crate) fn kept(&self) -> Setup {
        let mut kept = self.clone();
        kept.parts.sort_unstable();
        kept
    }

    /// Why the setup cannot stand of itself, whatever the section: no part, a part twice, margins or offset out of
    /// what their makers check.
    fn refused(&self) -> Option<CamRefusal> {
        if self.parts.is_empty() {
            return Some(CamRefusal::NoParts);
        }
        let mut seen = std::collections::BTreeSet::new();
        if let Some(part) = self.parts.iter().find(|part| !seen.insert(**part)) {
            return Some(CamRefusal::PartTwiceInSetup { part: *part });
        }
        let margins_whole = match self.stock {
            Stock::AroundParts(margins) => margins.whole(),
        };
        if !margins_whole {
            return Some(CamRefusal::MarginOutOfRange);
        }
        (!self.offset.whole()).then_some(CamRefusal::NoSuchOffset)
    }
}

/// A setup measured: the box of its stock and the point of its zero, in the world of the document (where the copies
/// are laid).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetupLaid {
    /// The box of the stock.
    pub stock: Span3,
    /// The work zero.
    pub zero: Point3,
}

/// One setup of the section with its id.
#[derive(Clone, Copy, Debug)]
pub struct SetupEntry<'a> {
    /// The id.
    pub id: SetupId,
    /// The setup.
    pub setup: &'a Setup,
}

impl CamSection {
    /// THE CHECK OF A SETUP in the section, for an operation that makes or changes it and for a file read: its own
    /// values, then why it does not measure (a part not in the section, a part kept unmeasured).
    pub(crate) fn setup_refused(&self, setup: &Setup) -> Option<CamRefusal> {
        setup.refused().or_else(|| self.measured(setup).err())
    }

    /// THE ONE MEASURE OF A SETUP: the box of its stock grown from the boxes of the copies of its parts, and its zero
    /// on that box. Read by the check of an operation, by the view and by a tool's preview of a draft not yet kept.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoParts`] for a setup of no part, [`CamRefusal::NoSuchPart`] for a part not in the section,
    /// [`CamRefusal::PartUnmeasured`] for a part kept before parts were measured.
    pub fn measured(&self, setup: &Setup) -> Result<SetupLaid, CamRefusal> {
        let mut over: Option<Span3> = None;
        for part in &setup.parts {
            let held = self.part(*part).ok_or(CamRefusal::NoSuchPart { part: *part })?;
            let span = match held.extent {
                PartExtent::Measured(span) => span,
                PartExtent::Unmeasured => return Err(CamRefusal::PartUnmeasured { part: *part }),
            };
            over = Some(over.map_or(span, |so_far| so_far.union(span)));
        }
        let over = over.ok_or(CamRefusal::NoParts)?;
        let stock = match setup.stock {
            Stock::AroundParts(margins) => margins.grown(over),
        };
        Ok(SetupLaid { stock, zero: setup.zero.on(stock) })
    }
}
