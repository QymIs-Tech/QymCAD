//! A setup of the Machining: which parts it machines, where on the table they lie, the stock they are cut from and
//! the work zero of the machine; and the kit of a machine and a controller programs are written for (`SetupKit`). The
//! one job owned here: the data of a setup and the one measure of it - the box of its stock grown from the copies of
//! its parts, the point of its zero on that box and the place of both on the table - read by the check of an
//! operation, the view, a tool's preview and the toolpaths alike.

use qymcad_doc::Name;
use qymcad_home::ResourceId;
use qymcad_math::{Angle, Bits128, Box3, Length, Placement, Point3, Rotation3, Span3, Unit3, Vec3};
use qymcad_toolpath::WorkOffset;
use serde::{Deserialize, Serialize};

use crate::rows::name_refused;
use crate::{CamRefusal, CamSection, PartCopyId, SetupId, StockMaterial};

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

/// WHERE THE STOCK OF A SETUP LIES ON THE TABLE, as the spindle sees it: X to the right, Y to the back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TablePlace {
    /// The middle of the stock from the middle of the table, along X.
    pub x: Length,
    /// The middle of the stock from the middle of the table, along Y.
    pub y: Length,
    /// How far the parts are turned on the table, counter-clockwise; the axes of the machine stay along the table.
    pub turn: Angle,
}

impl TablePlace {
    /// The furthest a stock lies from the middle of a table: ten metres, past the longest beds of gantry mills, where
    /// a number is a typing slip.
    pub const MOST: Length = Length::mm(10_000.0);

    /// Whether the numbers of the place are ones a stock can lie at.
    fn whole(self) -> bool {
        let fits = |along: Length| along.mm.is_finite() && along.mm.abs() <= TablePlace::MOST.mm;
        fits(self.x) && fits(self.y) && self.turn.to_radians().is_finite()
    }

    /// Whether it is the one a file does not say: the middle of the table, not turned.
    fn is_middle(&self) -> bool {
        *self == TablePlace::default()
    }
}

/// What a setup is made of: what a tool asks and what the section keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SetupStored", into = "SetupStored")]
pub struct Setup {
    /// The name the person gave it; `None`: shown by its place among the setups.
    pub name: Option<Name>,
    /// The parts it machines, each once, by id; one at least. Kept in the order of their ids.
    pub parts: Vec<PartCopyId>,
    /// Its stock.
    pub stock: Stock,
    /// Where its zero stands on the stock.
    pub zero: ZeroAt,
    /// The work offset that holds the zero on the machine.
    pub offset: WorkOffset,
    /// A machine and a controller of its own, kept by a project whose setups were each given one; `None`: written for
    /// those of the project ([`CamSection::kit_in`]).
    pub kit: Option<SetupKit>,
    /// The side of the parts the spindle comes from: their top, or their bottom - the parts turned over.
    pub side: SetupSide,
    /// What its stock is made of: the feeds and the speeds of its operations are offered by it. `None`: not chosen.
    pub material: Option<StockMaterial>,
    /// Where it lies on the table.
    pub place: TablePlace,
}

/// THE SIDE OF THE PARTS A SETUP CUTS FROM: their top as they stood in the CAD, or their bottom - the parts turned over
/// about X on the table, so the second setup of a part cut from both sides reaches what the first could not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SetupSide {
    /// From the top: the setup's axes are the world's.
    #[default]
    Top,
    /// From the bottom: the parts turned over about X - the setup's Y and Z against the world's.
    Bottom,
}

impl SetupSide {
    /// Both sides, the top first.
    pub const ALL: [SetupSide; 2] = [SetupSide::Top, SetupSide::Bottom];

    /// The turn from the axes of the setup to the world's.
    #[must_use]
    pub fn turn(self) -> Rotation3 {
        match self {
            SetupSide::Top => Rotation3::IDENTITY,
            SetupSide::Bottom => Rotation3::about(Unit3::X, Angle::degrees(180.0)),
        }
    }
}

/// A MACHINE AND A CONTROLLER PROGRAMS ARE WRITTEN FOR.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SetupKit {
    /// A controller of the shelf by its id, no machine: that of a setup of a section of version 5 or before, or one
    /// chosen with no machine; programs are written with the controller of the shelf of that id, no machine checked.
    Unbound {
        /// The controller, by the post's own id of it.
        controller: ResourceId,
    },
    /// A copy of the machine and of its controller kept in two side files of the section ([`crate::kit_name`]), so
    /// programs are written as they were when the person's files are gone. The section writes it, from the bytes asked.
    Copied(KitCopy),
}

/// The copy of a machine and of its controller.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitCopy {
    /// The id of the machine.
    pub machine: ResourceId,
    /// The id of the controller.
    pub controller: ResourceId,
    /// Which copy its keeper took it is, from 1: the side files of the copy are named by it, so a copy taken again
    /// puts files of new names.
    pub rev: u32,
    /// The digest of the bytes of the machine.
    pub machine_print: Bits128,
    /// The digest of the bytes of the controller.
    pub controller_print: Bits128,
}

impl SetupKit {
    /// The controller, by its id.
    #[must_use]
    pub fn controller(&self) -> &ResourceId {
        match self {
            SetupKit::Unbound { controller } | SetupKit::Copied(KitCopy { controller, .. }) => controller,
        }
    }

    /// The machine, by its id; `None` for none.
    #[must_use]
    pub fn machine(&self) -> Option<&ResourceId> {
        match self {
            SetupKit::Unbound { .. } => None,
            SetupKit::Copied(copy) => Some(&copy.machine),
        }
    }
}

/// A setup as a file keeps it: written for the machine of the project, or with a kit of its own, or - by version 5 and
/// before - with the id of its controller alone. Written and read by this one shape, so what is written reads back.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetupStored {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<Name>,
    parts: Vec<PartCopyId>,
    stock: Stock,
    zero: ZeroAt,
    offset: WorkOffset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kit: Option<SetupKit>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::codec::bare")]
    controller: Option<ResourceId>,
    #[serde(default)]
    side: SetupSide,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    material: Option<StockMaterial>,
    #[serde(default, skip_serializing_if = "TablePlace::is_middle")]
    place: TablePlace,
}

impl From<Setup> for SetupStored {
    fn from(setup: Setup) -> SetupStored {
        SetupStored {
            name: setup.name,
            parts: setup.parts,
            stock: setup.stock,
            zero: setup.zero,
            offset: setup.offset,
            kit: setup.kit,
            controller: None,
            side: setup.side,
            material: setup.material,
            place: setup.place,
        }
    }
}

impl TryFrom<SetupStored> for Setup {
    type Error = crate::codec::StoredFault;

    /// The step of a setup of version 5 or before to version 6: the id of its controller is a kit of no machine.
    fn try_from(stored: SetupStored) -> Result<Setup, crate::codec::StoredFault> {
        let kit = match (stored.kit, stored.controller) {
            (None, Some(controller)) => Some(SetupKit::Unbound { controller }),
            (kit, None) => kit,
            (Some(_), Some(_)) => return Err(crate::codec::StoredFault::NoKit),
        };
        Ok(Setup {
            name: stored.name,
            parts: stored.parts,
            stock: stored.stock,
            zero: stored.zero,
            offset: stored.offset,
            kit,
            side: stored.side,
            material: stored.material,
            place: stored.place,
        })
    }
}

impl Setup {
    /// A fresh setup of `parts` in the middle of the table: the default margins, zero and offset, written for the
    /// machine of the project.
    #[must_use]
    pub fn of(parts: Vec<PartCopyId>) -> Setup {
        Setup {
            name: None,
            parts,
            stock: Stock::AroundParts(Margins::DEFAULT),
            zero: ZeroAt::DEFAULT,
            offset: WorkOffset::FIRST,
            kit: None,
            side: SetupSide::Top,
            material: None,
            place: TablePlace::default(),
        }
    }

    /// The controller of a project with none chosen: GRBL, the controller of the hobby routers, by the id of its
    /// built-in description.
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

    /// Why the setup cannot stand of itself, whatever the section: no part, a part twice, margins, offset or place
    /// out of what their makers check.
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
        if !self.place.whole() {
            return Some(CamRefusal::PlaceOutOfRange);
        }
        (!self.offset.whole()).then_some(CamRefusal::NoSuchOffset)
    }

    /// THE TURN FROM THE AXES OF THE SETUP TO THE WORLD'S: turned over as its side says, and back by as far as its
    /// parts are turned on the table - the machine's axes lie along the table, and it is the parts that turn.
    #[must_use]
    pub fn turn(&self) -> Rotation3 {
        let over = self.side.turn();
        if self.place.turn == Angle::ZERO {
            return over;
        }
        over.after(Rotation3::about(Unit3::Z, Angle::radians(-self.place.turn.to_radians())))
    }
}

/// A setup measured: the box of its stock, its zero and the table under it, in the world of the document (where the
/// copies are laid).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetupLaid {
    /// The box of the stock in the axes of the setup, from its zero.
    pub block: Span3,
    /// The work zero, in the world.
    pub zero: Point3,
    /// The axes of the setup in the world: a point of the setup stands at `frame.point(p)` - the zero moved to, the
    /// axes turned as the setup turns them ([`Setup::turn`]).
    pub frame: Placement,
    /// Where its stock lies on the table.
    pub place: TablePlace,
}

impl SetupLaid {
    /// THE POINT `world` IN THE AXES OF THE SETUP.
    #[must_use]
    pub fn in_setup(self, world: Point3) -> Point3 {
        self.frame.inverse().point(world)
    }

    /// The height of the top of the stock - its face toward the spindle - over the zero, along the Z of the setup.
    #[must_use]
    pub fn stock_top(self) -> f64 {
        self.block.max.z
    }

    /// THE TABLE UNDER THE STOCK IN THE WORLD: its axes the setup's, its origin the middle of its top.
    #[must_use]
    pub fn table(self) -> Placement {
        let TablePlace { x, y, .. } = self.place;
        let middle = self.block.centre();
        let origin = Point3 { x: middle.x - x.mm, y: middle.y - y.mm, z: self.block.min.z };
        Placement { rotation: self.frame.rotation, shift: self.frame.point(origin).to_vec() }
    }

    /// The box of the stock as it lies on the table: from the middle of its top.
    #[must_use]
    pub fn on_table(self) -> Span3 {
        let TablePlace { x, y, .. } = self.place;
        let middle = self.block.centre();
        let by = Vec3 { x: x.mm - middle.x, y: y.mm - middle.y, z: -self.block.min.z };
        self.block.shifted(by)
    }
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
    /// THE CHECK OF A SETUP in the section, for an operation that makes or changes it and for a file read: its name
    /// ([`name_refused`]), its own values, then why it does not measure (a part not in the section, a part kept
    /// unmeasured).
    pub(crate) fn setup_refused(&self, setup: &Setup) -> Option<CamRefusal> {
        name_refused(setup.name.as_ref()).or_else(|| setup.refused()).or_else(|| self.measured(setup).err())
    }

    /// THE ONE MEASURE OF A SETUP: the box of its stock grown from the boxes of the copies of its parts, and its zero
    /// on that box. Read by the check of an operation, by the view and by a tool's preview of a draft not yet kept.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoParts`] for a setup of no part, [`CamRefusal::NoSuchPart`] for a part not in the section,
    /// [`CamRefusal::PartUnmeasured`] for a part kept before parts were measured.
    pub fn measured(&self, setup: &Setup) -> Result<SetupLaid, CamRefusal> {
        // the parts as the setup sees them, turned over by its side and turned on the table
        let turn = Placement { rotation: setup.turn(), shift: Vec3::ZERO };
        let seen = turn.inverse();
        let mut over = Box3::Empty;
        for part in &setup.parts {
            let held = self.part(*part).ok_or(CamRefusal::NoSuchPart { part: *part })?;
            let reached = held.reach(setup.place.turn).ok_or(CamRefusal::PartUnmeasured { part: *part })?;
            over = reached.into_iter().fold(over, |over, at| over.with(seen.point(at)));
        }
        let Box3::Spanned(over) = over else { return Err(CamRefusal::NoParts) };
        // the stock grown there - its top margin toward the spindle - and its zero placed on it, carried to the world
        let grown = match setup.stock {
            Stock::AroundParts(margins) => margins.grown(over),
        };
        let at = setup.zero.on(grown);
        let zero = turn.point(at);
        let block = grown.shifted(-at.to_vec());
        let frame = Placement { rotation: turn.rotation, shift: zero.to_vec() };
        Ok(SetupLaid { block, zero, frame, place: setup.place })
    }
}
