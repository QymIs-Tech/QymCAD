//! THE DOCUMENTS THE TOOL CONTRACTS START FROM, each built through the driver as a person builds it: a new document
//! from the File menu, a sketch on a plane or a face, its curves drawn by clicks and sized by dimensions, the sketch
//! finished, its region extruded; parts made in an assembly, stepped into, built and left.
//!
//! - `steps`: the person's steps the fixtures are made of (a block, a sketch on a plane, a part in an assembly).
//! - `sketch`, `part`, `assembly`: the fixtures of each workbench's contracts.
//!
//! The geometry of every fixture is what its contracts state (a block is 40 x 30 x 10 from the origin, its first
//! dimension the width along X; a second block stands 60 along X from the first).

mod assembly;
pub(crate) mod machining;
mod part;
mod sketch;
pub(crate) mod steps;

use qymcad_tool::{CurveKind, FixtureRef, ToolContract};

pub use steps::{
    Corners, FaceDrawn, PARAMETER, PARAMETER_VALUE, Parameter, Place, Round, Setup, block, circle, cylinder, extrude,
    extrude_on_face, lines, plane_xy, plane_xz, plane_yz, point, rectangle, select_rows, sketch_on,
};

use crate::driver::Driver;
use crate::error::DriverError;

/// A DOCUMENT A CONTRACT STARTS FROM.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fixture {
    /// A new part's sketch on XY, open, holding a 40 x 30 rectangle from the origin.
    RectangleInSketch,
    /// [`Fixture::RectangleInSketch`] with its width and its height given by dimensions laid as
    /// [`Fixture::RectangleSketch`] lays them: the height's label stands 8 right of the right side, at (48, 15).
    SizedRectangleInSketch,
    /// [`Fixture::RectangleInSketch`] with its bottom side picked.
    RectangleSidePicked,
    /// A sketch on XY, open, holding a circle of radius 10 about the origin.
    CircleInSketch,
    /// A sketch on XY, open, holding a line from (-20, 0) to (20, 0).
    LineInSketch,
    /// A sketch on XY, open, holding a quarter arc of radius 20 about the origin from (20, 0) to (0, 20).
    ArcInSketch,
    /// A sketch on XY, open, holding an ellipse about the origin, its major radius 20 along X and its minor 10.
    EllipseInSketch,
    /// A sketch on XY, open, holding a spline through (-20, 0), (-10, 10), (10, -10), (20, 0).
    SplineInSketch,
    /// A sketch on XY, open, holding two lines of 30 from the origin, along X and at 45 deg.
    TwoLinesInSketch,
    /// A sketch on XY, open, holding a line of 30 from the origin along X and one of 20 from the origin at 45 deg.
    TwoLinesOfTwoLengths,
    /// A sketch on XY, open, holding two circles of radius 5, about the origin and about (30, 0).
    TwoCirclesInSketch,
    /// A sketch on XY, open: a circle of radius 10 about the origin and a line from (-20, 0) to (20, 0) across it.
    LineThroughCircle,
    /// A sketch on XY, open: a line from the origin to (20, 0) and an upright line across its way at x = 30.
    LineShortOfLine,
    /// A sketch on XY, open: one chain of the line tool from (30, 0) to the origin and up to (0, 30).
    CornerInSketch,
    /// A sketch on XY, open: a line from (10, 5) to (30, 25), picked, and an upright line from (0, -20) to (0, 20).
    LineAndAxisPicked,
    /// [`Fixture::LineAndAxisPicked`] with the first line copied to the clipboard by the base point (10, 5).
    LineAndAxisCopied,
    /// A sketch on XY, open: a line from (-20, 0) to (20, 0) and an upright line from (0, -20) to (0, 20), both
    /// picked.
    LinesCrossingPicked,
    /// [`Fixture::Block`] with a sketch opened on its top face.
    SketchOnBlockTop,
    /// A new part, nothing in it.
    FirstPart,
    /// A new part with a finished sketch on XY of a 40 x 30 rectangle from the origin (width 40 its first dimension,
    /// height 30), the sketch selected.
    RectangleSketch,
    /// [`Fixture::RectangleSketch`] extruded 10: the block 40 x 30 x 10 from the origin.
    Block,
    /// [`Fixture::Block`] with its two front uprights rounded R3: its top and bottom front lines go on tangent into the
    /// roundings, a chain of tangent edges.
    BlockWithPosts,
    /// The block drilled right through at (20, 15), 20 across.
    BlockWithHole,
    /// A plate 60 x 40 x 10 with a boss R8, 20 high, standing on three of its corners, joined to it.
    PlateWithBosses,
    /// The block with a boss 20 x 10 x 10 on its top at (10, 10) and a bore 4 across, 15 deep, at (20, 15) on the boss.
    BlockWithBossAndBore,
    /// The block drilled right through at (20, 15) with the tap drill of M20, 17.5 across.
    BlockTappedForM20,
    /// A cylinder 20 across and 10 high standing on XY about (20, 15).
    CylinderBody,
    /// The block with its top copied out as a sheet and its front copied out as another, meeting edge to edge.
    BlockAndTwoSheets,
    /// The block with its top copied out as a sheet, and a boss 10 across standing on the top at (20, 15) up to 20.
    BlockSheetAndBoss,
    /// The mesh of the block imported as a body of a mesh.
    MeshOfBlock,
    /// The block 40 x 30 x 10 about the origin moved by nothing, opened from a file of the released program.
    BlockMovedInFile,
    /// [`Fixture::BlockMovedInFile`] with a datum plane given outright 5 above XY, as the released program kept a plane
    /// set by hand or one whose base was lost.
    PlaneByHandInFile,
    /// A square of 10 on XY from the origin and a straight line of 40 up the front plane, both selected in that order.
    SweepStraight,
    /// The block, and a square of 4 on the side plane YZ over the block's top front edge, from (0, 10) to (4, 14) in Y
    /// and Z, selected: a profile to sweep along that edge.
    SquareOverEdge,
    /// A square of 10 on XY from the origin and a square of 20 thirty above from (-5, -5), both selected.
    LoftSquares,
    /// A 40 x 20 x 10 block from (200, -10) to (240, 10).
    BlockOffAxis,
    /// The block split 5 below its top, the lower piece grown by a boss reaching 1000 mm^3 into the upper one, the
    /// upper piece selected.
    OverlappingPiecesUpperPicked,
    /// A new assembly, nothing in it.
    EmptyAssembly,
    /// An assembly holding one part with the block in it.
    BlockInAssembly,
    /// [`Fixture::BlockInAssembly`] with the block picked.
    BlockInAssemblyPicked,
    /// An assembly of two parts, the second block 60 along X from the first; nothing grounded.
    TwoBlocksInAssembly,
    /// Three blocks 60 apart along X.
    ThreeBlocksInAssembly,
    /// The block and a shaft 20 across and 10 high about (70, 20); nothing grounded.
    BlockAndShaftInAssembly,
    /// Two uprights 10 thick and 40 high standing 40 apart along X, a tab 20 x 30 x 10 between them.
    TwoWallsAndATab,
    /// Three blocks joined by two revolute joints, held where the blocks were made.
    TwoHingesInAssembly,
    /// Three blocks joined by a revolute joint and a slider, held where the blocks were made.
    HingeAndSliderInAssembly,
    /// Two plates of a file brought by the Insert command, the second a copy of the first 30 along X, a pin on the
    /// first, and a block 60 along X.
    BlockAndCopyInAssembly,
    /// A sketch of a first part of an assembly, a rectangle 40 x 30 on XY, extruded 10 into a second part: the second's
    /// body built from a sketch beside it, held by a reference to the sketch.
    SketchOfANeighbourExtrudedIntoAPart,
    /// [`Fixture::Block`] brought into the Machining, turned on for it, and the Machining worked in with nothing
    /// selected: the copy of the block on its table.
    BlockInMachining,
    /// [`Fixture::BlockInMachining`] with a setup of the copy made by "Set up" as it offers itself: the stock the box
    /// of the block grown by the margins offered, the zero at the front left corner of its top; nothing selected.
    BlockOnSetup,
    /// [`Fixture::BlockWithHole`] brought into the Machining and set up as [`Fixture::BlockOnSetup`], both clicked on
    /// its top at (5, 5), clear of the hole: a top a pocket clears over its hole; nothing selected.
    HoleBlockOnSetup,
    /// Two blocks of an assembly 60 apart along X, each drilled through at (20, 15) of its own, 20 across, brought into
    /// the Machining and set up together; nothing selected.
    TwoHoledBlocksOnSetup,
    /// The block with holes of 6 through at (8, 8) and (32, 8), of 10, 5 deep, at (20, 22), and of 4 into its front,
    /// brought into the Machining and set up by clicks on its top at (36, 26); nothing selected.
    HolesBlockOnSetup,
    /// The block brought into the Machining, a sketch on its top holding a line from (5, 5) to (25, 5) drawn after in
    /// the CAD, and a setup of its copy; nothing selected.
    LinedBlockOnSetup,
    /// [`Fixture::LinedBlockOnSetup`] with the sketch of its line selected by its row in the CAD, and the Machining
    /// chosen again: the selection a person makes before "Engrave".
    LineSelectedOnSetup,
    /// The block brought into the Machining, a sketch on its top holding a rectangle from (5, 3) to (25, 7) - a stroke
    /// 4 mm wide - drawn after in the CAD, and a setup of its copy; nothing selected.
    StrokedBlockOnSetup,
    /// [`Fixture::StrokedBlockOnSetup`] with the sketch of its stroke selected by its row in the CAD, and the Machining
    /// chosen again: the selection a person makes before "V-carve".
    StrokeSelectedOnSetup,
    /// The block brought into the Machining, a sketch on its top holding a circle of radius 3 about (10, 10) and a lone
    /// point at (30, 20) drawn after in the CAD, and a setup of its copy; nothing selected: places of holes to drill.
    SpottedBlockOnSetup,
    /// [`Fixture::LinedBlockOnSetup`] with an arc of radius 10 about (15, 15) from (5, 15) by
    /// (15, 5) to (21, 7) in place of the line; every one passes (15, 5).
    ArcOnSetup,
    /// [`Fixture::LinedBlockOnSetup`] with a circle of radius 10 about (15, 15) in place of the line;
    /// every one passes (15, 5).
    CircleOnSetup,
    /// [`Fixture::LinedBlockOnSetup`] with an ellipse about (15, 12), its major radius 10 along X and
    /// its minor 7, in place of the line; every one passes (15, 5).
    EllipseOnSetup,
    /// [`Fixture::LinedBlockOnSetup`] with a spline through (5, 2), (11, 7), (19, 3) and (25, 8) in
    /// place of the line; every one passes (15, 5), the spline between two of its points.
    SplineOnSetup,
    /// [`Fixture::BlockOnSetup`] with "Contour" applied on the top of its copy: the first operation of the plan,
    /// "Contour 1"; nothing selected.
    ContourOnSetup,
    /// [`Fixture::BlockOnSetup`] with the block made 5 mm taller in the CAD after it was brought in: a part the CAD
    /// changed under its copy; nothing selected.
    ChangedBlockOnSetup,
    /// The block on a setup with its contour kept as a template, the template chosen on the bar of "Apply template".
    TemplateChosenOnSetup,
    /// The block of an assembly and a round body round it ([`qymcad_tool::kit::DRUM`]), another part, both brought into
    /// the Machining, the copy of the drum laid beside the block; nothing selected.
    BlockAndDrumInMachining,
    /// [`Fixture::BlockAndDrumInMachining`] with a setup of the block whose stock is the copy of the drum; nothing
    /// selected.
    BlockInDrumOnSetup,
}

impl Fixture {
    /// Every fixture.
    pub const ALL: [Fixture; 67] = [
        Fixture::RectangleInSketch,
        Fixture::SizedRectangleInSketch,
        Fixture::RectangleSidePicked,
        Fixture::CircleInSketch,
        Fixture::LineInSketch,
        Fixture::ArcInSketch,
        Fixture::EllipseInSketch,
        Fixture::SplineInSketch,
        Fixture::TwoLinesInSketch,
        Fixture::TwoLinesOfTwoLengths,
        Fixture::TwoCirclesInSketch,
        Fixture::LineThroughCircle,
        Fixture::LineShortOfLine,
        Fixture::CornerInSketch,
        Fixture::LineAndAxisPicked,
        Fixture::LineAndAxisCopied,
        Fixture::LinesCrossingPicked,
        Fixture::SketchOnBlockTop,
        Fixture::FirstPart,
        Fixture::RectangleSketch,
        Fixture::Block,
        Fixture::BlockWithPosts,
        Fixture::BlockWithHole,
        Fixture::PlateWithBosses,
        Fixture::BlockWithBossAndBore,
        Fixture::BlockTappedForM20,
        Fixture::CylinderBody,
        Fixture::BlockAndTwoSheets,
        Fixture::BlockSheetAndBoss,
        Fixture::MeshOfBlock,
        Fixture::BlockMovedInFile,
        Fixture::PlaneByHandInFile,
        Fixture::SweepStraight,
        Fixture::SquareOverEdge,
        Fixture::LoftSquares,
        Fixture::BlockOffAxis,
        Fixture::OverlappingPiecesUpperPicked,
        Fixture::EmptyAssembly,
        Fixture::BlockInAssembly,
        Fixture::BlockInAssemblyPicked,
        Fixture::TwoBlocksInAssembly,
        Fixture::ThreeBlocksInAssembly,
        Fixture::BlockAndShaftInAssembly,
        Fixture::TwoWallsAndATab,
        Fixture::TwoHingesInAssembly,
        Fixture::HingeAndSliderInAssembly,
        Fixture::BlockAndCopyInAssembly,
        Fixture::SketchOfANeighbourExtrudedIntoAPart,
        Fixture::BlockInMachining,
        Fixture::BlockOnSetup,
        Fixture::HoleBlockOnSetup,
        Fixture::HolesBlockOnSetup,
        Fixture::TwoHoledBlocksOnSetup,
        Fixture::LinedBlockOnSetup,
        Fixture::LineSelectedOnSetup,
        Fixture::StrokedBlockOnSetup,
        Fixture::StrokeSelectedOnSetup,
        Fixture::SpottedBlockOnSetup,
        Fixture::ArcOnSetup,
        Fixture::CircleOnSetup,
        Fixture::EllipseOnSetup,
        Fixture::SplineOnSetup,
        Fixture::ContourOnSetup,
        Fixture::ChangedBlockOnSetup,
        Fixture::TemplateChosenOnSetup,
        Fixture::BlockAndDrumInMachining,
        Fixture::BlockInDrumOnSetup,
    ];

    /// The code a contract names the fixture by.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Fixture::RectangleInSketch => "rectangle-in-sketch",
            Fixture::SizedRectangleInSketch => "sized-rectangle-in-sketch",
            Fixture::RectangleSidePicked => "rectangle-side-picked",
            Fixture::CircleInSketch => "circle-in-sketch",
            Fixture::LineInSketch => "line-in-sketch",
            Fixture::ArcInSketch => "arc-in-sketch",
            Fixture::EllipseInSketch => "ellipse-in-sketch",
            Fixture::SplineInSketch => "spline-in-sketch",
            Fixture::TwoLinesInSketch => "two-lines-in-sketch",
            Fixture::TwoLinesOfTwoLengths => "two-lines-of-two-lengths",
            Fixture::TwoCirclesInSketch => "two-circles-in-sketch",
            Fixture::LineThroughCircle => "line-through-circle",
            Fixture::LineShortOfLine => "line-short-of-line",
            Fixture::CornerInSketch => "corner-in-sketch",
            Fixture::LineAndAxisPicked => "line-and-axis-picked",
            Fixture::LineAndAxisCopied => "line-and-axis-copied",
            Fixture::LinesCrossingPicked => "lines-crossing-picked",
            Fixture::SketchOnBlockTop => "sketch-on-block-top",
            Fixture::FirstPart => "first-part",
            Fixture::RectangleSketch => "rectangle-sketch",
            Fixture::Block => "block",
            Fixture::BlockWithPosts => "block-with-posts",
            Fixture::BlockWithHole => "block-with-hole",
            Fixture::PlateWithBosses => "plate-with-bosses",
            Fixture::BlockWithBossAndBore => "block-with-boss-and-bore",
            Fixture::BlockTappedForM20 => "block-tapped-for-m20",
            Fixture::CylinderBody => "cylinder-body",
            Fixture::BlockAndTwoSheets => "block-and-two-sheets",
            Fixture::BlockSheetAndBoss => "block-sheet-and-boss",
            Fixture::MeshOfBlock => "mesh-of-block",
            Fixture::BlockMovedInFile => "block-moved-in-file",
            Fixture::PlaneByHandInFile => "plane-by-hand-in-file",
            Fixture::SweepStraight => "sweep-straight",
            Fixture::SquareOverEdge => "square-over-edge",
            Fixture::LoftSquares => "loft-squares",
            Fixture::BlockOffAxis => "block-off-axis",
            Fixture::OverlappingPiecesUpperPicked => "overlapping-pieces-upper-picked",
            Fixture::EmptyAssembly => "empty-assembly",
            Fixture::BlockInAssembly => "block-in-assembly",
            Fixture::BlockInAssemblyPicked => "block-in-assembly-picked",
            Fixture::TwoBlocksInAssembly => "two-blocks-in-assembly",
            Fixture::ThreeBlocksInAssembly => "three-blocks-in-assembly",
            Fixture::BlockAndShaftInAssembly => "block-and-shaft-in-assembly",
            Fixture::TwoWallsAndATab => "two-walls-and-a-tab",
            Fixture::TwoHingesInAssembly => "two-hinges-in-assembly",
            Fixture::HingeAndSliderInAssembly => "hinge-and-slider-in-assembly",
            Fixture::BlockAndCopyInAssembly => "block-and-copy-in-assembly",
            Fixture::SketchOfANeighbourExtrudedIntoAPart => "sketch-of-a-neighbour-extruded-into-a-part",
            Fixture::BlockInMachining => "block-in-machining",
            Fixture::BlockOnSetup => "block-on-setup",
            Fixture::HoleBlockOnSetup => "hole-block-on-setup",
            Fixture::TwoHoledBlocksOnSetup => "two-holed-blocks-on-setup",
            Fixture::HolesBlockOnSetup => "holes-block-on-setup",
            Fixture::LinedBlockOnSetup => "lined-block-on-setup",
            Fixture::LineSelectedOnSetup => "line-selected-on-setup",
            Fixture::StrokedBlockOnSetup => "stroked-block-on-setup",
            Fixture::StrokeSelectedOnSetup => "stroke-selected-on-setup",
            Fixture::SpottedBlockOnSetup => "spotted-block-on-setup",
            Fixture::ArcOnSetup => "arced-block-on-setup",
            Fixture::CircleOnSetup => "circled-block-on-setup",
            Fixture::EllipseOnSetup => "ellipsed-block-on-setup",
            Fixture::SplineOnSetup => "splined-block-on-setup",
            Fixture::ContourOnSetup => "contour-on-setup",
            Fixture::ChangedBlockOnSetup => "changed-block-on-setup",
            Fixture::TemplateChosenOnSetup => "template-chosen-on-setup",
            Fixture::BlockAndDrumInMachining => "block-and-drum-in-machining",
            Fixture::BlockInDrumOnSetup => "block-in-drum-on-setup",
        }
    }

    /// The fixture a contract names; `None` for a document of a plugin's archive or a code the harness does not
    /// build.
    #[must_use]
    pub fn of(fixture: &FixtureRef) -> Option<Fixture> {
        match fixture {
            FixtureRef::Builtin(code) => Fixture::ALL.into_iter().find(|known| known.code() == code.code().as_str()),
            FixtureRef::Plugin(_) => None,
        }
    }

    /// Every fixture the contracts name that the harness does not build: empty when the catalogue is whole.
    #[must_use]
    pub fn missing(contracts: &[ToolContract]) -> Vec<FixtureRef> {
        let mut missing: Vec<FixtureRef> = Vec::new();
        for contract in contracts {
            let named = std::iter::once(&contract.fixture).chain(contract.fixtures.iter().map(|case| &case.fixture));
            for fixture in named {
                if matches!(fixture, FixtureRef::Builtin(_))
                    && Fixture::of(fixture).is_none()
                    && !missing.contains(fixture)
                {
                    missing.push(fixture.clone());
                }
            }
        }
        missing
    }

    /// The sketch of the harness holding one curve of `kind`.
    #[must_use]
    pub fn of_curve(kind: CurveKind) -> Fixture {
        match kind {
            CurveKind::Line => Fixture::LineInSketch,
            CurveKind::Arc => Fixture::ArcInSketch,
            CurveKind::Circle => Fixture::CircleInSketch,
            CurveKind::Ellipse => Fixture::EllipseInSketch,
            CurveKind::Spline => Fixture::SplineInSketch,
        }
    }

    /// The block of the harness on its setup, one curve of `kind` drawn on its top.
    #[must_use]
    pub fn of_curve_on_setup(kind: CurveKind) -> Fixture {
        match kind {
            CurveKind::Line => Fixture::LinedBlockOnSetup,
            CurveKind::Arc => Fixture::ArcOnSetup,
            CurveKind::Circle => Fixture::CircleOnSetup,
            CurveKind::Ellipse => Fixture::EllipseOnSetup,
            CurveKind::Spline => Fixture::SplineOnSetup,
        }
    }

    /// BUILD THE FIXTURE through the driver, from a new document, as a person builds it.
    ///
    /// # Errors
    /// The first gesture of the building that could not be made.
    pub fn build(self, driver: &mut Driver) -> Result<(), DriverError> {
        self.build_in(driver, Setup::PLAIN)
    }

    /// BUILD THE FIXTURE as `setup` places it: in a part of an assembly, in a sub-assembly, with a named value made
    /// first, always from the CAD. What the tools keep is forgotten first, as on a fresh home
    /// ([`Driver::forget_kept`]): a tool keeps the
    /// choices it was put down with until its next take, and the gestures of a fixture take them - a dimension kept on
    /// the arc length refuses the line of a block, a rectangle kept from its centre lays a plane 80 x 30 where 40 x 30
    /// was meant, a fillet kept with "Radius per edge" ticked hides the "Add a point" its ordinary clicks press.
    ///
    /// # Errors
    /// The first gesture of the building that could not be made.
    pub fn build_in(self, driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
        driver.forget_kept();
        // a fixture is built in the CAD: an add-on chosen before stays chosen over a new document
        machining::leave_machining(driver)?;
        self.laid_in(driver, setup)?;
        // the work over the part is done at the assembly: stepped back up out of the part the fixture stands in; an
        // assembly fixture is built at the assembly already, and has no part to step out of
        if setup.place == Place::AssemblyOverPart && part_worked_in(driver)? {
            driver.finish_open()?;
        }
        Ok(())
    }

    /// The fixture laid as `setup` places it, the choices the tools keep forgotten before ([`Fixture::build_in`]).
    fn laid_in(self, driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
        match self {
            Fixture::RectangleInSketch => sketch::rectangle_in_sketch(driver, setup),
            Fixture::SizedRectangleInSketch => sketch::sized_rectangle_in_sketch(driver, setup),
            Fixture::RectangleSidePicked => sketch::rectangle_side_picked(driver, setup),
            Fixture::CircleInSketch => sketch::circle_in_sketch(driver, setup),
            Fixture::LineInSketch => sketch::line_in_sketch(driver, setup),
            Fixture::ArcInSketch => sketch::arc_in_sketch(driver, setup),
            Fixture::EllipseInSketch => sketch::ellipse_in_sketch(driver, setup),
            Fixture::SplineInSketch => sketch::spline_in_sketch(driver, setup),
            Fixture::TwoLinesInSketch => sketch::two_lines_in_sketch(driver, setup),
            Fixture::TwoLinesOfTwoLengths => sketch::two_lines_of_two_lengths(driver, setup),
            Fixture::TwoCirclesInSketch => sketch::two_circles_in_sketch(driver, setup),
            Fixture::LineThroughCircle => sketch::line_through_circle(driver, setup),
            Fixture::LineShortOfLine => sketch::line_short_of_line(driver, setup),
            Fixture::CornerInSketch => sketch::corner_in_sketch(driver, setup),
            Fixture::LineAndAxisPicked => sketch::line_and_axis_picked(driver, setup),
            Fixture::LineAndAxisCopied => sketch::line_and_axis_copied(driver, setup),
            Fixture::LinesCrossingPicked => sketch::lines_crossing_picked(driver, setup),
            Fixture::SketchOnBlockTop => sketch::sketch_on_block_top(driver, setup),
            Fixture::FirstPart => part::first_part(driver, setup),
            Fixture::RectangleSketch => part::rectangle_sketch(driver, setup),
            Fixture::Block => part::block_fixture(driver, setup),
            Fixture::BlockWithPosts => part::block_with_posts(driver, setup),
            Fixture::BlockWithHole => part::block_with_hole(driver, setup),
            Fixture::PlateWithBosses => part::plate_with_bosses(driver, setup),
            Fixture::BlockWithBossAndBore => part::block_with_boss_and_bore(driver, setup),
            Fixture::BlockTappedForM20 => part::block_tapped_for_m20(driver, setup),
            Fixture::CylinderBody => part::cylinder_body(driver, setup),
            Fixture::BlockAndTwoSheets => part::block_and_two_sheets(driver, setup),
            Fixture::BlockSheetAndBoss => part::block_sheet_and_boss(driver, setup),
            Fixture::MeshOfBlock => part::mesh_of_block(driver, setup),
            Fixture::BlockMovedInFile => part::block_moved_in_file(driver, setup),
            Fixture::PlaneByHandInFile => part::plane_by_hand_in_file(driver, setup),
            Fixture::SweepStraight => part::sweep_straight(driver, setup),
            Fixture::SquareOverEdge => part::square_over_edge(driver, setup),
            Fixture::LoftSquares => part::loft_squares(driver, setup),
            Fixture::BlockOffAxis => part::block_off_axis(driver, setup),
            Fixture::OverlappingPiecesUpperPicked => part::overlapping_pieces_upper_picked(driver, setup),
            Fixture::EmptyAssembly => assembly::empty_assembly(driver, setup),
            Fixture::BlockInAssembly => assembly::block_in_assembly(driver, setup),
            Fixture::BlockInAssemblyPicked => assembly::block_in_assembly_picked(driver, setup),
            Fixture::TwoBlocksInAssembly => assembly::two_blocks_in_assembly(driver, setup),
            Fixture::ThreeBlocksInAssembly => assembly::three_blocks_in_assembly(driver, setup),
            Fixture::BlockAndShaftInAssembly => assembly::block_and_shaft_in_assembly(driver, setup),
            Fixture::TwoWallsAndATab => assembly::two_walls_and_a_tab(driver, setup),
            Fixture::TwoHingesInAssembly => assembly::two_hinges_in_assembly(driver, setup),
            Fixture::HingeAndSliderInAssembly => assembly::hinge_and_slider_in_assembly(driver, setup),
            Fixture::BlockAndCopyInAssembly => assembly::block_and_copy_in_assembly(driver, setup),
            Fixture::SketchOfANeighbourExtrudedIntoAPart => assembly::sketch_of_a_neighbour_extruded(driver, setup),
            Fixture::BlockInMachining => machining::block_in_machining(driver, setup),
            Fixture::BlockOnSetup => machining::block_on_setup(driver, setup),
            Fixture::HoleBlockOnSetup => machining::hole_block_on_setup(driver, setup),
            Fixture::TwoHoledBlocksOnSetup => machining::two_holed_blocks_on_setup(driver, setup),
            Fixture::HolesBlockOnSetup => machining::holes_block_on_setup(driver, setup),
            Fixture::LinedBlockOnSetup => machining::lined_block_on_setup(driver, setup),
            Fixture::LineSelectedOnSetup => machining::line_selected_on_setup(driver, setup),
            Fixture::StrokedBlockOnSetup => machining::sketched_block_on_setup(driver, setup, machining::Drawn::Stroke),
            Fixture::StrokeSelectedOnSetup => {
                machining::sketch_selected_on_setup(driver, setup, machining::Drawn::Stroke)
            }
            Fixture::SpottedBlockOnSetup => machining::sketched_block_on_setup(driver, setup, machining::Drawn::Spots),
            Fixture::ArcOnSetup => machining::sketched_block_on_setup(driver, setup, machining::Drawn::Arc),
            Fixture::CircleOnSetup => machining::sketched_block_on_setup(driver, setup, machining::Drawn::Circle),
            Fixture::EllipseOnSetup => machining::sketched_block_on_setup(driver, setup, machining::Drawn::Ellipse),
            Fixture::SplineOnSetup => machining::sketched_block_on_setup(driver, setup, machining::Drawn::Spline),
            Fixture::ContourOnSetup => machining::contour_on_setup(driver, setup),
            Fixture::ChangedBlockOnSetup => machining::changed_block_on_setup(driver, setup),
            Fixture::TemplateChosenOnSetup => machining::template_chosen_on_setup(driver, setup),
            Fixture::BlockAndDrumInMachining => machining::block_and_drum_in_machining(driver, setup),
            Fixture::BlockInDrumOnSetup => machining::block_in_drum_on_setup(driver, setup),
        }
    }

    /// BUILD THE FIXTURE A CONTRACT NAMES.
    ///
    /// # Errors
    /// [`DriverError::NoSuchFixture`] for a fixture the harness does not build; what [`Fixture::build`] answers.
    pub fn build_named(fixture: &FixtureRef, driver: &mut Driver) -> Result<(), DriverError> {
        Fixture::named(fixture)?.build(driver)
    }

    /// THE FIXTURE A CONTRACT NAMES, as the harness builds it.
    ///
    /// # Errors
    /// [`DriverError::NoSuchFixture`] for a fixture the harness does not build: a document of a plugin's archive.
    pub fn named(fixture: &FixtureRef) -> Result<Fixture, DriverError> {
        Fixture::of(fixture).ok_or_else(|| DriverError::NoSuchFixture { fixture: fixture.clone() })
    }
}

/// Whether a part is the component worked in.
///
/// # Errors
/// [`DriverError::NotRunning`] when the program has ended.
fn part_worked_in(driver: &Driver) -> Result<bool, DriverError> {
    driver
        .harness()
        .read(|read| {
            read.context()
                .active()
                .and_then(|active| read.doc().component(active))
                .is_some_and(|component| component.kind == qymcad_doc::ComponentKind::Part)
        })
        .ok_or(DriverError::NotRunning)
}
