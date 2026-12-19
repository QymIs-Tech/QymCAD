//! The clamps of a setup: what holds the stock on the table - a strap over its edge, a jaw of a vise beside it, a bolt
//! of the table, a block, or the copy of a body brought in - each where it stands from the middle of the stock, on the
//! table or on the top of the stock. The one job owned here: a clamp as the section keeps it, its check, and the
//! triangles of the clamps of a setup in its axes, which the check of a path, the simulation and the view read.

use qymcad_math::{Angle, Box3, Length, Placement, Point2, Point3, Rotation3, Span3, Unit3, Vec3, tol};
use qymcad_mesh::{Mesh, Triangle3};
use serde::{Deserialize, Serialize};

use crate::{CamRefusal, CamSection, PartCopyId, SetupId, SetupLaid, TablePlace};

/// How many flats a bolt is drawn and checked with round it: 32 stand within 0.5 % of its radius, finer than the cell
/// of the grid it is read on for any bolt under 60 mm.
const BOLT_SIDES: u32 = 32;
/// The largest size of a clamp: a vise of two metres is a typing slip.
const MOST: Length = Length::mm(2_000.0);

/// The kind of the id of a clamp.
#[derive(Debug)]
pub enum FixtureRecord {}

/// The id of a clamp.
pub type FixtureId = crate::CamId<FixtureRecord>;

/// THE SHAPE OF A CLAMP: one of the simple shapes, sized, or the copy of a body brought in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FixtureShape {
    /// A strap: a bar laid along X over the edge of the stock, its bolt standing out of its middle.
    Strap(StrapSize),
    /// A jaw of a vise: a block along X beside the stock.
    ViseJaw(BlockSize),
    /// A block: a stop, a parallel, a support.
    Block(BlockSize),
    /// A bolt of the table, or a stud with its nut.
    Bolt(BoltSize),
    /// The copy of a body brought in that holds the stock: a vise drawn in the CAD.
    Copy(PartCopyId),
}

/// The sizes of a block, along X, Y and Z before it is turned.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockSize {
    /// Along X.
    pub length: Length,
    /// Along Y.
    pub width: Length,
    /// Up.
    pub height: Length,
}

/// The sizes of a strap and its bolt.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrapSize {
    /// The bar.
    pub bar: BlockSize,
    /// The bolt through its middle, standing over the bar.
    pub bolt: BoltSize,
}

/// The sizes of a bolt: across its head or nut, and how high it stands over what it stands on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoltSize {
    /// Across.
    pub diameter: Length,
    /// How high.
    pub height: Length,
}

/// What a clamp stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FixtureStands {
    /// The table: its bottom at the bottom of the stock.
    #[default]
    Table,
    /// The top of the stock: a strap over its edge.
    Stock,
    /// A face clicked - the top of a copy, of another clamp, of a step: its bottom this far over the bottom of the
    /// stock.
    Face {
        /// How far over the bottom of the stock.
        over: Length,
    },
    /// The copy of a body where the body stands in the CAD by the parts of the setup; its place moves it from there.
    AsDrawn,
}

impl FixtureStands {
    /// The table and the top of the stock, the two standings of no height of their own.
    pub const ALL: [FixtureStands; 2] = [FixtureStands::Table, FixtureStands::Stock];
}

/// WHERE A CLAMP STANDS: its middle from the middle of the stock seen from above, in the axes of the setup, turned
/// about its middle - so a stock made larger or moved on the table carries its clamps along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureAt {
    /// Along X.
    pub x: Length,
    /// Along Y.
    pub y: Length,
    /// Turned, counter-clockwise from above.
    pub turn: Angle,
    /// What it stands on.
    #[serde(default)]
    pub stands: FixtureStands,
}

/// A CLAMP OF A SETUP.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    /// The setup it holds the stock of.
    pub setup: SetupId,
    /// Its shape.
    pub shape: FixtureShape,
    /// Where it stands.
    pub at: FixtureAt,
}

/// A clamp of the section with its id.
#[derive(Clone, Copy, Debug)]
pub struct FixtureEntry<'a> {
    /// Its id.
    pub id: FixtureId,
    /// The clamp.
    pub fixture: &'a Fixture,
}

/// Change the clamp `id` to `fixture`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixtureChangeAsk {
    /// Which.
    pub id: FixtureId,
    /// What it is now.
    pub fixture: Fixture,
}

/// Why a clamp is not made or changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FixtureRefusal {
    /// A size is not above zero, or past the most a clamp is.
    SizeOutOfRange {
        /// The size.
        size: Length,
        /// The most.
        most: Length,
    },
    /// It stands farther from the stock than a table is long ([`TablePlace::MOST`]).
    TooFar {
        /// How far.
        off: Length,
    },
    /// A simple shape standing on the table inside the stock seen from above: a jaw goes beside the stock, a strap on
    /// its top.
    InsideStock,
    /// The copy is a part a setup machines: it is cut, it holds nothing.
    CopyMachined {
        /// The part.
        part: PartCopyId,
    },
}

impl BlockSize {
    /// The sizes, in order.
    fn sizes(self) -> [Length; 3] {
        [self.length, self.width, self.height]
    }

    /// The box of it, its middle at the origin seen from above, its bottom at `bottom`.
    fn span(self, bottom: f64) -> Span3 {
        let half = Vec3 { x: self.length.mm / 2.0, y: self.width.mm / 2.0, z: 0.0 };
        Span3 {
            min: Point3 { x: -half.x, y: -half.y, z: bottom },
            max: Point3 { x: half.x, y: half.y, z: bottom + self.height.mm },
        }
    }
}

impl BoltSize {
    /// The bolt turned about its axis, its bottom at `bottom`.
    fn mesh(self, bottom: f64) -> Result<Mesh, qymcad_mesh::MeshRefusal> {
        let radius = self.diameter.mm / 2.0;
        let top = bottom + self.height.mm;
        let outline = [
            Point2 { x: 0.0, y: bottom },
            Point2 { x: radius, y: bottom },
            Point2 { x: radius, y: top },
            Point2 { x: 0.0, y: top },
        ];
        Mesh::turned(&outline, BOLT_SIDES)
    }
}

/// What a box of a clamp is the box of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixtureBoxOf {
    /// The bar of a strap, a jaw, a block.
    Bar,
    /// A bolt, alone or standing out of the bar of a strap.
    Bolt,
}

/// A BOX OF A CLAMP in its own frame: what it is of and its span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixtureBox {
    /// What it is the box of.
    pub of: FixtureBoxOf,
    /// Its span, the middle of the clamp at the origin seen from above, its bottom at zero.
    pub span: Span3,
}

impl FixtureShape {
    /// THE BOXES IT IS MADE OF in its own frame, as its mesh stands ([`FixtureShape::mesh`]): the bar, then the bolt
    /// over it; none for a copy. What the arrows of its sizes stand on.
    #[must_use]
    pub fn boxes(self) -> Vec<FixtureBox> {
        let bolt = |size: BoltSize, bottom: f64| {
            let half = size.diameter.mm / 2.0;
            FixtureBox {
                of: FixtureBoxOf::Bolt,
                span: Span3 {
                    min: Point3 { x: -half, y: -half, z: bottom },
                    max: Point3 { x: half, y: half, z: bottom + size.height.mm },
                },
            }
        };
        match self {
            FixtureShape::Strap(strap) => vec![
                FixtureBox { of: FixtureBoxOf::Bar, span: strap.bar.span(0.0) },
                bolt(strap.bolt, strap.bar.height.mm),
            ],
            FixtureShape::ViseJaw(size) | FixtureShape::Block(size) => {
                vec![FixtureBox { of: FixtureBoxOf::Bar, span: size.span(0.0) }]
            }
            FixtureShape::Bolt(size) => vec![bolt(size, 0.0)],
            FixtureShape::Copy(_) => Vec::new(),
        }
    }

    /// The sizes it is made of; none for a copy.
    fn sizes(self) -> Vec<Length> {
        match self {
            FixtureShape::Strap(strap) => {
                let mut sizes = strap.bar.sizes().to_vec();
                sizes.extend([strap.bolt.diameter, strap.bolt.height]);
                sizes
            }
            FixtureShape::ViseJaw(size) | FixtureShape::Block(size) => size.sizes().to_vec(),
            FixtureShape::Bolt(bolt) => vec![bolt.diameter, bolt.height],
            FixtureShape::Copy(_) => Vec::new(),
        }
    }

    /// THE MESH IT IS MADE OF in its own frame, its middle at the origin seen from above, its bottom at zero; `None`
    /// for
    /// a copy, whose triangles the caller reads off its side file.
    ///
    /// # Errors
    ///
    /// [`qymcad_mesh::MeshRefusal`] for sizes no mesh holds - none a checked clamp has.
    pub fn mesh(self) -> Result<Option<Mesh>, qymcad_mesh::MeshRefusal> {
        match self {
            // the bolt stands out of the top of the bar
            FixtureShape::Strap(strap) => {
                let pieces = [Mesh::cuboid(strap.bar.span(0.0))?, strap.bolt.mesh(strap.bar.height.mm)?];
                Mesh::joined(&pieces).map(Some)
            }
            FixtureShape::ViseJaw(size) | FixtureShape::Block(size) => Mesh::cuboid(size.span(0.0)).map(Some),
            FixtureShape::Bolt(size) => size.mesh(0.0).map(Some),
            FixtureShape::Copy(_) => Ok(None),
        }
    }
}

impl Fixture {
    /// WHY IT IS NO CLAMP of a setup whose stock is `laid`, or `None`: its sizes and place ([`Fixture::kept_refused`]),
    /// or a simple shape on the table inside the stock. A copy is checked against the section by
    /// [`CamSection::fixture_refused`].
    #[must_use]
    pub fn refused(&self, laid: SetupLaid) -> Option<FixtureRefusal> {
        self.kept_refused().or_else(|| {
            let simple = !matches!(self.shape, FixtureShape::Copy(_));
            // a bottom under the top of the stock, over it seen from above, stands in the stock
            let low = self.frame(laid, None).shift.z < laid.block.max.z - tol::SAME_POINT.mm;
            let inside = simple
                && low
                && self.box_in(laid).is_some_and(|span| overlaps_from_above(TwoBoxes { one: span, other: laid.block }));
            inside.then_some(FixtureRefusal::InsideStock)
        })
    }

    /// Why it is no clamp whatever its stock: a size not above zero or past the most, a place farther than a table.
    /// What a section read must hold; where it stands against a stock changed since is said, not refused.
    #[must_use]
    pub fn kept_refused(&self) -> Option<FixtureRefusal> {
        let wrong = |size: &Length| !(size.mm.is_finite() && size.mm > 0.0 && size.mm <= MOST.mm);
        if let Some(size) = self.shape.sizes().into_iter().find(wrong) {
            return Some(FixtureRefusal::SizeOutOfRange { size, most: MOST });
        }
        if let FixtureStands::Face { over } = self.at.stands
            && !(over.mm.is_finite() && (0.0..=MOST.mm).contains(&over.mm))
        {
            return Some(FixtureRefusal::SizeOutOfRange { size: over, most: MOST });
        }
        let off = self.at.x.mm.hypot(self.at.y.mm);
        let placed = off.is_finite() && off <= TablePlace::MOST.mm && self.at.turn.to_radians().is_finite();
        (!placed).then_some(FixtureRefusal::TooFar { off: Length::mm(off) })
    }

    /// WHERE ITS FRAME STANDS IN THE AXES OF THE SETUP `laid`: its middle from the middle of the stock, its bottom on
    /// the table, on the top of the stock or on the face it was put on; a copy standing as drawn from `drawn`, the
    /// middle of the bottom of its copy as its body stands in the CAD (on the table at the middle of the stock while
    /// that is not known).
    #[must_use]
    pub fn frame(&self, laid: SetupLaid, drawn: Option<Point3>) -> Placement {
        let middle = laid.block.centre();
        let from = match self.at.stands {
            FixtureStands::Table => Point3 { z: laid.block.min.z, ..middle },
            FixtureStands::Stock => Point3 { z: laid.block.max.z, ..middle },
            FixtureStands::Face { over } => Point3 { z: laid.block.min.z + over.mm, ..middle },
            FixtureStands::AsDrawn => drawn.unwrap_or(Point3 { z: laid.block.min.z, ..middle }),
        };
        Placement {
            rotation: Rotation3::about(Unit3::Z, self.at.turn),
            shift: Vec3 { x: from.x + self.at.x.mm, y: from.y + self.at.y.mm, z: from.z },
        }
    }

    /// The box of a simple shape in the axes of the setup `laid`; `None` for a copy.
    fn box_in(&self, laid: SetupLaid) -> Option<Span3> {
        let frame = self.frame(laid, None);
        let mesh = self.shape.mesh().ok()??;
        let corners = mesh.placed_triangles().flat_map(|triangle| triangle.moved(frame).corners).collect::<Vec<_>>();
        match Box3::of_points(corners) {
            Box3::Spanned(span) => Some(span),
            Box3::Empty => None,
        }
    }
}

/// Two boxes seen from above.
#[derive(Clone, Copy)]
struct TwoBoxes {
    one: Span3,
    other: Span3,
}

/// Whether the two boxes of `boxes` share more than a touch seen from above.
fn overlaps_from_above(boxes: TwoBoxes) -> bool {
    let TwoBoxes { one, other } = boxes;
    let gap = tol::SAME_POINT.mm;
    one.min.x < other.max.x - gap
        && other.min.x < one.max.x - gap
        && one.min.y < other.max.y - gap
        && other.min.y < one.max.y - gap
}

/// THE CLAMPS OF A SETUP as a check reads them: their triangles in the axes of the setup and their box.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FixturesLaid {
    /// Every triangle of every clamp.
    pub triangles: Vec<Triangle3>,
    /// The box of them all; `None` for no clamp.
    pub span: Option<Span3>,
    /// How many were left out with no shape to read: a copy whose side file is not read.
    pub unread: u32,
}

/// What the clamps of a setup are laid from: the setup measured, its clamps, and the triangles of the copies among them
/// in the frames of their copies, read by the caller off their side files as the simulation reads its parts.
#[derive(Clone, Copy)]
pub struct FixturesAsk<'a> {
    /// The setup.
    pub laid: SetupLaid,
    /// Its clamps.
    pub fixtures: &'a [Fixture],
    /// The copy of a part laid for a clamp.
    pub copy: &'a dyn Fn(PartCopyId) -> Option<CopyLaid>,
}

/// THE COPY OF A PART LAID FOR A CLAMP: its triangles in the axes of the setup, the middle of its box at the origin
/// seen from above and its bottom at zero, and where that point stands as its body stands in the CAD.
#[derive(Clone, Debug, PartialEq)]
pub struct CopyLaid {
    /// Its triangles.
    pub triangles: Vec<Triangle3>,
    /// The middle of the bottom of its box as drawn, in the axes of the setup.
    pub drawn: Point3,
}

/// The triangles of one clamp in its own frame, and where a copy among them stands as drawn.
struct Own {
    triangles: Vec<Triangle3>,
    drawn: Option<Point3>,
}

/// THE CLAMPS OF A SETUP LAID in its axes: the one door the check of a path, the simulation and the view read them by.
/// A clamp whose copy has no shape to read is left out and counted.
#[must_use]
pub fn fixtures_laid(ask: FixturesAsk<'_>) -> FixturesLaid {
    let mut laid = FixturesLaid::default();
    for fixture in ask.fixtures {
        // a simple shape has no drawing to stand as: only a copy stands where its body is drawn
        let own: Option<Own> = match fixture.shape {
            FixtureShape::Copy(part) => {
                (ask.copy)(part).map(|copy| Own { triangles: copy.triangles, drawn: Some(copy.drawn) })
            }
            shape @ (FixtureShape::Strap(_)
            | FixtureShape::ViseJaw(_)
            | FixtureShape::Block(_)
            | FixtureShape::Bolt(_)) => shape
                .mesh()
                .ok()
                .flatten()
                .map(|mesh| Own { triangles: mesh.placed_triangles().collect(), drawn: None }),
        };
        let Some(own) = own else {
            laid.unread = laid.unread.saturating_add(1);
            continue;
        };
        let frame = fixture.frame(ask.laid, own.drawn);
        laid.triangles.extend(own.triangles.into_iter().map(|triangle| triangle.moved(frame)));
    }
    laid.span = match Box3::of_points(laid.triangles.iter().flat_map(|triangle| triangle.corners)) {
        Box3::Spanned(span) => Some(span),
        Box3::Empty => None,
    };
    laid
}

impl CamSection {
    /// WHY `fixture` MAY NOT BE PUT INTO THE SECTION: what it must hold to be kept
    /// ([`CamSection::fixture_kept_refused`]),
    /// its setup not measured, or its own check against the stock ([`Fixture::refused`]).
    #[must_use]
    pub fn fixture_refused(&self, fixture: &Fixture) -> Option<CamRefusal> {
        if let Some(refused) = self.fixture_kept_refused(fixture) {
            return Some(refused);
        }
        let setup = self.setup(fixture.setup)?;
        match self.measured(setup) {
            Ok(laid) => fixture.refused(laid).map(|refused| CamRefusal::Fixture { fixture: refused }),
            Err(refusal) => Some(refusal),
        }
    }

    /// Why `fixture` may not be kept by the section: its setup not held, its sizes or place
    /// ([`Fixture::kept_refused`]),
    /// a copy not brought in or one a setup machines.
    pub(crate) fn fixture_kept_refused(&self, fixture: &Fixture) -> Option<CamRefusal> {
        if self.setup(fixture.setup).is_none() {
            return Some(CamRefusal::NoSuchSetup { setup: fixture.setup });
        }
        if let FixtureShape::Copy(part) = fixture.shape {
            if self.part(part).is_none() {
                return Some(CamRefusal::NoSuchPart { part });
            }
            if self.setups_of(part).next().is_some() {
                return Some(CamRefusal::Fixture { fixture: FixtureRefusal::CopyMachined { part } });
            }
        }
        fixture.kept_refused().map(|refused| CamRefusal::Fixture { fixture: refused })
    }

    /// The clamps of the setup `setup`, in the order of their ids.
    pub fn fixtures_of(&self, setup: SetupId) -> impl Iterator<Item = FixtureEntry<'_>> {
        self.fixtures().filter(move |entry| entry.fixture.setup == setup)
    }
}
