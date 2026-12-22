//! A setup of the Machining: which parts it machines, where on the table they lie, the stock they are cut from and
//! the work zero of the machine; and the kit of a machine and a controller programs are written for (`SetupKit`). The
//! one job owned here: the data of a setup and the one measure of it - the box of its stock grown from the copies of
//! its parts, the point of its zero on that box and the place of both on the table - read by the check of an
//! operation, the view, a tool's preview and the toolpaths alike.

use qymcad_doc::Name;
use qymcad_home::ResourceId;
use qymcad_math::{
    Angle, Bits128, Box3, FrameAxes, Length, Placement, Point2, Point3, Rotation3, Span3, Unit3, Vec3, tol,
};
use qymcad_toolpath::WorkOffset;
use serde::{Deserialize, Serialize};

use crate::rows::name_refused;
use crate::stock::{Laid, PartsSeen};
use crate::{
    CamRefusal, CamSection, FixtureRefusal, FixtureShape, PartCopyId, PartPoint, SetupId, Stock, StockFault, StockForm,
    StockMaterial, ZeroAt, codec::StoredFault,
};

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
    /// Where the tools of the cuts after a facing are touched off for their Z zero.
    pub zero_height: ZeroHeight,
}

/// WHERE THE TOOLS OF A SETUP ARE TOUCHED OFF FOR THEIR Z ZERO after a facing: the top of a raw stock may be crooked,
/// so once it is faced each new tool is touched on the faced floor and that floor set as the zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZeroHeight {
    /// Where the zero of the setup is set, for every cut.
    #[default]
    AsSet,
    /// On the floor the facings before a cut left: its program measured from there, its tool touched off there.
    OnFaced,
}

impl ZeroHeight {
    /// Whether it is the zero as set: what a setup keeps unwritten.
    #[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
    fn is_as_set(&self) -> bool {
        *self == ZeroHeight::AsSet
    }
}

/// THE SIDE OF THE PARTS A SETUP CUTS FROM: their top as they stood in the CAD, their bottom - the parts turned over
/// about X on the table, so the second setup of a part cut from both sides reaches what the first could not - or the
/// side a flat face of a part turns from, that face set down on the table.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum SetupSide {
    /// From the top: the setup's axes are the world's.
    #[default]
    Top,
    /// From the bottom: the parts turned over about X - the setup's Y and Z against the world's.
    Bottom,
    /// The parts set on the table by a flat face of one of them: that face down, the spindle over the side facing it.
    OnFace(FaceDown),
}

impl SetupSide {
    /// The two sides a tool offers as choices of their own, the top first: the third is a face picked.
    pub const PLAIN: [SetupSide; 2] = [SetupSide::Top, SetupSide::Bottom];

    /// The turn from the axes of the setup to the world's: for a face, the one [`FaceDown::new`] made.
    #[must_use]
    pub fn turn(self) -> Rotation3 {
        match self {
            SetupSide::Top => Rotation3::IDENTITY,
            SetupSide::Bottom => Rotation3::about(Unit3::X, Angle::degrees(180.0)),
            SetupSide::OnFace(face) => face.turn,
        }
    }
}

/// A FLAT FACE A SETUP SETS ITS PARTS DOWN ON: its outward normal in the world the copies are laid in, and the turn
/// that
/// lays it down, made once by [`FaceDown::new`] so no reader of the side can fail to make it. A copy turns in the world
/// only when its part is brought in again.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "FaceDownStored", into = "FaceDownStored")]
pub struct FaceDown {
    part: PartCopyId,
    normal: Unit3,
    x: XAlong,
    turn: Rotation3,
}

/// WHICH WAY THE X OF A SETUP SET DOWN BY A FACE RUNS.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum XAlong {
    /// As near the world's X as the face lets (the world's Y where the face looks along X).
    #[default]
    World,
    /// Along a way in the world - an edge picked on the parts, reversed where the person flips it - taken square to
    /// the face.
    Picked(Unit3),
}

/// What a face set down is asked of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceAsk {
    /// The part whose face it is.
    pub part: PartCopyId,
    /// Its outward normal, in the world.
    pub normal: Unit3,
    /// Which way the X of the setup runs.
    pub x: XAlong,
}

/// How a file keeps a face down: the part, the normal and the way of X; the turn is made again on reading. A file
/// whose X runs by the world carries no `x`, as one written before X could be picked.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FaceDownStored {
    part: PartCopyId,
    normal: Unit3,
    #[serde(default, skip_serializing_if = "by_world")]
    x: XAlong,
}

/// Whether X runs by the world: what a file leaves unwritten.
fn by_world(x: &XAlong) -> bool {
    *x == XAlong::World
}

/// How near the world's X the way up of a face set down may lie for X still to lay the X of the setup along the face:
/// cos 45 deg. Nearer X, the world's Y does; either way the hint stands at least 45 deg off the way up, so the frame is
/// laid.
const LYING_ALONG_X: f64 = std::f64::consts::FRAC_1_SQRT_2;

impl FaceDown {
    /// THE FACE `ask` NAMES, set down: the setup's Z the reverse of its normal - the spindle over the side the face
    /// turns from - its X the part of the way picked square to Z, or as near the world's X as the face lets (the
    /// world's Y where the face looks along X). The bottom face set down by the world is the top of the parts as they
    /// stood; the top face is the parts turned over about X. `None` where the way picked runs along the normal: it
    /// lays no X.
    #[must_use]
    pub fn new(ask: FaceAsk) -> Option<FaceDown> {
        let FaceAsk { part, normal, x } = ask;
        let up = normal.reversed();
        let x_hint = match x {
            // |along x up| is the sine of their angle: within the angle two faces meet tangentially (1e-4 rad) the part
            // of the way square to Z is noise of the edge as drawn, and X would turn by it - refused, not laid at
            // random
            XAlong::Picked(along) if along.get().cross(up.get()).length() <= tol::TANGENT.to_radians() => {
                return None;
            }
            XAlong::Picked(along) => along,
            XAlong::World if up.get().dot(Unit3::X.get()).abs() >= LYING_ALONG_X => Unit3::Y,
            XAlong::World => Unit3::X,
        };
        let turn = Rotation3::from_axes(FrameAxes { normal: up, x_hint })?;
        Some(FaceDown { part, normal, x, turn })
    }

    /// Which way its X runs.
    #[must_use]
    pub fn x(self) -> XAlong {
        self.x
    }

    /// The part whose face it is.
    #[must_use]
    pub fn part(self) -> PartCopyId {
        self.part
    }

    /// Its outward normal, in the world.
    #[must_use]
    pub fn normal(self) -> Unit3 {
        self.normal
    }
}

impl TryFrom<FaceDownStored> for FaceDown {
    type Error = StoredFault;

    fn try_from(stored: FaceDownStored) -> Result<FaceDown, StoredFault> {
        FaceDown::new(FaceAsk { part: stored.part, normal: stored.normal, x: stored.x }).ok_or(StoredFault::NoFace)
    }
}

impl From<FaceDown> for FaceDownStored {
    fn from(face: FaceDown) -> FaceDownStored {
        FaceDownStored { part: face.part, normal: face.normal, x: face.x }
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
    #[serde(default, skip_serializing_if = "ZeroHeight::is_as_set")]
    zero_height: ZeroHeight,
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
            zero_height: setup.zero_height,
        }
    }
}

impl TryFrom<SetupStored> for Setup {
    type Error = StoredFault;

    /// The step of a setup of version 5 or before to version 6: the id of its controller is a kit of no machine.
    fn try_from(stored: SetupStored) -> Result<Setup, StoredFault> {
        let kit = match (stored.kit, stored.controller) {
            (None, Some(controller)) => Some(SetupKit::Unbound { controller }),
            (kit, None) => kit,
            (Some(_), Some(_)) => return Err(StoredFault::NoKit),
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
            zero_height: stored.zero_height,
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
            stock: Stock::DEFAULT,
            zero: ZeroAt::DEFAULT,
            offset: WorkOffset::FIRST,
            kit: None,
            side: SetupSide::Top,
            material: None,
            place: TablePlace::default(),
            zero_height: ZeroHeight::AsSet,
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
        if !self.stock.whole() {
            return Some(CamRefusal::MarginOutOfRange);
        }
        if let Some(part) = self.off_parts() {
            return Some(part);
        }
        if !self.place.whole() {
            return Some(CamRefusal::PlaceOutOfRange);
        }
        (!self.offset.whole()).then_some(CamRefusal::NoSuchOffset)
    }

    /// Why a part the setup names beside its parts is not one of them, or is: the part a zero or a face is picked on,
    /// which must be machined by it; the body of its stock, which must not.
    fn off_parts(&self) -> Option<CamRefusal> {
        if let ZeroAt::Picked(PartPoint { part, .. }) = self.zero
            && !self.parts.contains(&part)
        {
            return Some(CamRefusal::ZeroOffParts { part });
        }
        if let SetupSide::OnFace(face) = self.side
            && !self.parts.contains(&face.part)
        {
            return Some(CamRefusal::FaceOffParts { part: face.part });
        }
        let Stock::Body(body) = self.stock else { return None };
        self.parts.contains(&body.copy).then_some(CamRefusal::StockIsPart { part: body.copy })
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
    /// The work zero as the setup sets it, in the world: the origin of `frame`, or over or under it where the tools are
    /// touched off on another level ([`crate::OpZero`]). A height from the zero is measured from it.
    pub zero: Point3,
    /// The axes of the setup in the world: a point of the setup stands at `frame.point(p)` - the zero moved to, the
    /// axes turned as the setup turns them ([`Setup::turn`]).
    pub frame: Placement,
    /// Where its stock lies on the table.
    pub place: TablePlace,
    /// The form of its stock within the box.
    pub form: StockForm,
    /// The top of the material left over the zero, along the Z of the setup: the top of the stock, or the floor of a
    /// facing cut before ([`CamSection::measured_before`]). What a cut starts from and what its heights from the top
    /// of the stock are measured from.
    pub left_top: f64,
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

    /// The setup with its top faced down to `floor`: a floor over the material left leaves it as it is.
    #[must_use]
    pub fn faced_to(self, floor: f64) -> SetupLaid {
        SetupLaid { left_top: self.left_top.min(floor), ..self }
    }

    /// THE FLOOR A FACING LEFT UNDER THE TOP OF THE STOCK, over the zero; `None` where nothing is faced.
    pub(crate) fn faced(self) -> Option<f64> {
        (self.left_top < self.stock_top() - tol::SAME_POINT.mm).then_some(self.left_top)
    }

    /// THE SETUP WITH ITS AXES MOVED ALONG ITS Z TO `level`, where a tool is touched off, its stock measured from
    /// there; the world it stands in and the zero as set are the same.
    pub(crate) fn zero_at_level(self, level: f64) -> SetupLaid {
        let touched = self.frame.point(Point3 { x: 0.0, y: 0.0, z: level });
        let frame = Placement { rotation: self.frame.rotation, shift: touched.to_vec() };
        let block = self.block.shifted(Vec3 { x: 0.0, y: 0.0, z: -level });
        SetupLaid { block, frame, left_top: self.left_top - level, ..self }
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
        name_refused(setup.name.as_ref())
            .or_else(|| setup.refused())
            .or_else(|| self.held_as_fixture(&setup.parts))
            .or_else(|| self.measured(setup).err())
    }

    /// The refusal of machining a part a clamp is the copy of: it holds the stock, it is not cut.
    fn held_as_fixture(&self, parts: &[PartCopyId]) -> Option<CamRefusal> {
        self.fixtures().find_map(|entry| match entry.fixture.shape {
            FixtureShape::Copy(part) if parts.contains(&part) => {
                Some(CamRefusal::Fixture { fixture: FixtureRefusal::CopyMachined { part } })
            }
            FixtureShape::Copy(_)
            | FixtureShape::Strap(_)
            | FixtureShape::ViseJaw(_)
            | FixtureShape::Block(_)
            | FixtureShape::Bolt(_) => None,
        })
    }

    /// THE ONE MEASURE OF A SETUP: the box of its stock grown from the boxes of the copies of its parts, and its zero
    /// on that box. Read by the check of an operation, by the view and by a tool's preview of a draft not yet kept.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoParts`] for a setup of no part, [`CamRefusal::NoSuchPart`] for a part not in the section,
    /// [`CamRefusal::PartUnmeasured`] for a part kept before parts were measured.
    pub fn measured(&self, setup: &Setup) -> Result<SetupLaid, CamRefusal> {
        self.measured_within(setup, self.setups().count())
    }

    /// The measure of `setup`, a rest of a setup before measured through at most `depth` setups more: the setups a
    /// rest is of run back through the section, so a chain that loops is refused, never measured for ever.
    fn measured_within(&self, setup: &Setup, depth: usize) -> Result<SetupLaid, CamRefusal> {
        // the parts as the setup sees them, turned over by its side and turned on the table
        let turn = Placement { rotation: setup.turn(), shift: Vec3::ZERO };
        let seen = turn.inverse();
        let over = self.reached(&setup.parts, setup.place.turn, seen, Vec3::ZERO)?;
        // the stock there - its top toward the spindle - and its zero placed on it, carried to the world
        let parts = PartsSeen { span: over, outline: self.outline_across(setup, turn)? };
        let of_parts = setup.stock.over(&parts).map_err(|fault| CamRefusal::Stock { fault })?;
        let laid = self.grown_by_section(setup, of_parts, StockSeen { seen, depth })?;
        let at = match setup.zero {
            ZeroAt::Stock(point) => point.on(laid.span),
            ZeroAt::Picked(picked) => {
                let held = self.part(picked.part).ok_or(CamRefusal::NoSuchPart { part: picked.part })?;
                seen.point(held.placed.point(picked.at))
            }
        };
        let zero = turn.point(at);
        let block = laid.span.shifted(-at.to_vec());
        let frame = Placement { rotation: turn.rotation, shift: zero.to_vec() };
        Ok(SetupLaid { block, zero, frame, place: setup.place, form: laid.form, left_top: block.max.z })
    }

    /// The box of the copies of `parts` as a setup sees them through `seen`, turned by `turn` on the table, each moved
    /// by `by` on the table first.
    fn reached(&self, parts: &[PartCopyId], turn: Angle, seen: Placement, by: Vec3) -> Result<Span3, CamRefusal> {
        let mut over = Box3::Empty;
        for part in parts {
            let held = self.part(*part).ok_or(CamRefusal::NoSuchPart { part: *part })?;
            let reached = held.reach(turn).ok_or(CamRefusal::PartUnmeasured { part: *part })?;
            over = reached.into_iter().fold(over, |over, at| over.with(seen.point(at + by)));
        }
        let Box3::Spanned(over) = over else { return Err(CamRefusal::NoParts) };
        Ok(over)
    }

    /// THE OUTLINE OF THE PARTS OF `setup` SEEN ALONG THE AXIS OF ITS BAR, in the plane across it: the points nothing of
    /// them reaches past. `turn` carries the axes of the setup to the world. Empty for a stock of another kind.
    fn outline_across(&self, setup: &Setup, turn: Placement) -> Result<Vec<Point2>, CamRefusal> {
        let Stock::Bar(bar) = setup.stock else { return Ok(Vec::new()) };
        let plane = bar.axis().across();
        let along = turn.rotation.apply_unit(plane.normal());
        let seen = turn.inverse();
        let mut points = Vec::new();
        for part in &setup.parts {
            let held = self.part(*part).ok_or(CamRefusal::NoSuchPart { part: *part })?;
            let rim = held.seen_along(along).ok_or(CamRefusal::PartUnmeasured { part: *part })?;
            points.extend(rim.into_iter().map(|at| plane.project(seen.point(at))));
        }
        Ok(qymcad_math::hull(points))
    }

    /// HOW FAR THE BODY TAKEN AS THE STOCK OF `setup` STANDS FROM ITS COPY on the table: it stands round the parts as
    /// it stands round them in the CAD, and its copy was laid aside when it was brought in, so it is moved back by
    /// what tells its landing from that of the first part. Nothing for a stock of another kind.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoParts`] for a setup of no part, [`CamRefusal::NoSuchPart`] for a part or a body gone.
    pub fn body_stands_by(&self, setup: &Setup) -> Result<Vec3, CamRefusal> {
        let Stock::Body(body) = setup.stock else { return Ok(Vec3::ZERO) };
        self.copy_stands_by(setup, body.copy)
    }

    /// HOW FAR THE COPY `copy` OF A BODY STANDS FROM WHERE IT LIES ON THE TABLE to stand by the parts of `setup` as it
    /// stands by them in the CAD: every copy was laid aside when it was brought in, so it is moved back by what tells
    /// its landing from that of the first part - the stock of a body and a clamp drawn in the CAD alike.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoParts`] for a setup of no part, [`CamRefusal::NoSuchPart`] for a part or the copy gone.
    pub fn copy_stands_by(&self, setup: &Setup, copy: PartCopyId) -> Result<Vec3, CamRefusal> {
        let laid_by =
            |id: PartCopyId| self.part(id).map(|part| part.laid_by).ok_or(CamRefusal::NoSuchPart { part: id });
        let first = setup.parts.first().copied().ok_or(CamRefusal::NoParts)?;
        Ok(laid_by(first)? - laid_by(copy)?)
    }

    /// THE STOCK OF A BODY OR OF A REST, grown from what the section holds: the box of the parts `laid` taken with the
    /// box of the copy of the body as it stands round them in the CAD - refused where it does not hold them - or of the
    /// stock of the setup before carried into the axes of this one, so the
    /// stock holds the parts as every stock does. The other kinds are laid by the parts alone, as they come.
    fn grown_by_section(&self, setup: &Setup, laid: Laid, asked: StockSeen) -> Result<Laid, CamRefusal> {
        let StockSeen { seen, depth } = asked;
        let other = match setup.stock {
            Stock::AroundParts(_) | Stock::Box(_) | Stock::Bar(_) => return Ok(laid),
            Stock::Body(body) => {
                let by = self.body_stands_by(setup)?;
                let reached = self.reached(&[body.copy], setup.place.turn, seen, by)?;
                // a body the parts stand out of leaves a piece of them in the air: no stock is laid of it; the two
                // boxes are each measured from their own meshes, and a face they share comes out a hair apart
                if !reached.grown(tol::HELD).holds(laid.span) {
                    return Err(CamRefusal::Stock { fault: StockFault::BodyUnderParts });
                }
                reached
            }
            Stock::Rest(rest) => {
                let before = self.setup(rest.after).ok_or(CamRefusal::NoSuchSetup { setup: rest.after })?;
                let Some(deeper) = depth.checked_sub(1) else {
                    return Err(CamRefusal::RestNotBefore { setup: rest.after });
                };
                let left = self.measured_within(before, deeper)?;
                let corners = left.block.corners().map(|at| seen.point(left.frame.point(at)));
                let Box3::Spanned(span) = corners.into_iter().fold(Box3::Empty, Box3::with) else {
                    return Err(CamRefusal::NoParts);
                };
                span
            }
        };
        let both = other.corners().into_iter().fold(Box3::Spanned(laid.span), Box3::with);
        let Box3::Spanned(span) = both else { return Ok(laid) };
        Ok(Laid { span, form: laid.form })
    }
}

/// What a stock grown from the section is seen through: the turn into the axes of the setup, and how many setups more
/// a rest may run back through.
#[derive(Clone, Copy)]
struct StockSeen {
    seen: Placement,
    depth: usize,
}
