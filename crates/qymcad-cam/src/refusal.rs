//! Why a change of the CAM section, or its bytes, are refused, in named variants. The one job owned here: every
//! refusal of the section reaches the person in words ([`Said`], exhaustive).

use qymcad_math::Length;
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

use qymcad_toolpath::InputRefusal;

use crate::{FixtureId, FixtureRefusal, OperationId, PartCopyId, ProgramId, SetupId, TouchFault};

/// Why a change of the CAM section, or its bytes, are refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CamRefusal {
    /// Nothing was given to bring in.
    NothingToImport,
    /// The body is already brought in as this part.
    AlreadyImported {
        /// The part.
        part: PartCopyId,
    },
    /// One body is named twice in one bringing in.
    Twice,
    /// A part asked to move or turn by what is no number.
    NotLaid,
    /// No part of this id in the section.
    NoSuchPart {
        /// The id asked.
        part: PartCopyId,
    },
    /// The copy holds no shape.
    NoShape,
    /// The source is as it was copied: nothing to bring in again.
    Unchanged {
        /// The part.
        part: PartCopyId,
    },
    /// The bytes are no CAM section.
    Unreadable,
    /// The section could not be written.
    Unwritable,
    /// Every id of a part, or every count of bringing a part in, was given.
    NoMoreIds,
    /// A setup is asked of no part.
    NoParts,
    /// One part named twice in one setup.
    PartTwiceInSetup {
        /// The part.
        part: PartCopyId,
    },
    /// No setup of this id.
    NoSuchSetup {
        /// The id asked.
        setup: SetupId,
    },
    /// A contour of no chain.
    NoChain,
    /// A blank name of a setup or of an operation.
    NameBlank,
    /// Rows of the plan asked of an operation, and none among them.
    NoRowsNamed,
    /// Chains at two levels of the setup asked of one contour: one level is cut with one set of heights.
    ChainsAtLevels,
    /// The copy of the machine or of the controller asked holds no bytes.
    KitEmpty,
    /// A setup is asked with a machine of its own it does not keep: the machine is the project's.
    KitNotHeld,
    /// The machine or the controller asked is the one the project is written for.
    KitUnchanged,
    /// A place on the table out of reach: past [`crate::TablePlace::MOST`], or not a number.
    PlaceOutOfRange,
    /// The setup is as asked: nothing to change.
    SetupUnchanged {
        /// The setup.
        setup: SetupId,
    },
    /// The operations of the setup stand in the order of their cutters already, every rule of the work kept.
    OrderUnchanged {
        /// The setup.
        setup: SetupId,
    },
    /// A part kept by an older file holds no measure: brought in again, it is measured.
    PartUnmeasured {
        /// The part.
        part: PartCopyId,
    },
    /// The part is machined in a setup: the setup goes first.
    PartInSetup {
        /// The part.
        part: PartCopyId,
        /// The setup.
        setup: SetupId,
    },
    /// An operation of the setup cuts on the part the change leaves out.
    PartCut {
        /// The part.
        part: PartCopyId,
        /// The operation.
        operation: OperationId,
    },
    /// A margin below zero, past a metre or not a number; a size of a stock of its own not above zero or past ten
    /// metres.
    MarginOutOfRange,
    /// A stock of its own sizes the parts do not fit in.
    Stock {
        /// Which stock and how.
        fault: crate::StockFault,
    },
    /// A body chosen as the stock of a setup that machines it.
    StockIsPart {
        /// The part.
        part: PartCopyId,
    },
    /// A cut by the rest after an operation of its setup that has no path: what it would find is not known.
    RestAfterUncut {
        /// That operation.
        operation: OperationId,
    },
    /// A cut by the rest with a cutter too small for the cells the stock of its setup is kept in.
    RestCoarse {
        /// The side of a cell.
        cell: Length,
        /// The least diameter of the cutter taken with it.
        least: Length,
    },
    /// The strategy of a cut by the rest refused.
    Rest {
        /// Why, in the toolpath's words.
        rest: qymcad_toolpath::RestRefusal,
    },
    /// The rest of a setup asked of one that does not stand before it, or that runs back to it.
    RestNotBefore {
        /// The setup the rest is asked of.
        setup: SetupId,
    },
    /// A zero picked on a part the setup does not machine.
    ZeroOffParts {
        /// The part.
        part: PartCopyId,
    },
    /// A face set down of a part the setup does not machine.
    FaceOffParts {
        /// The part.
        part: PartCopyId,
    },
    /// A clamp that is no clamp, or that may not stand where it is asked.
    Fixture {
        /// Why.
        fixture: FixtureRefusal,
    },
    /// No clamp of this id in the section.
    NoSuchFixture {
        /// The id asked.
        fixture: FixtureId,
    },
    /// The clamp is as it is asked.
    FixtureUnchanged {
        /// The clamp.
        fixture: FixtureId,
    },
    /// A part taken out that a clamp is the copy of.
    PartIsFixture {
        /// The part.
        part: PartCopyId,
        /// The clamp.
        fixture: FixtureId,
    },
    /// A number no program takes: 1 to 99 999.
    ProgramNumberOutOfRange {
        /// The number asked.
        number: u32,
    },
    /// A program of chosen operations with none chosen.
    ProgramEmpty,
    /// An operation chosen for a program of another setup.
    OperationNotOfSetup {
        /// The operation.
        operation: OperationId,
        /// The setup of the program.
        setup: SetupId,
    },
    /// No program of this id in the section.
    NoSuchProgram {
        /// The id asked.
        program: ProgramId,
    },
    /// The program is as it is asked.
    ProgramUnchanged {
        /// The program.
        program: ProgramId,
    },
    /// A program asked into another setup: a program writes the setup it was made of.
    ProgramSetupChanged {
        /// The program.
        program: ProgramId,
    },
    /// A folder of programs that is not beside the project: absolute, on another drive, too far up, or of a name that
    /// is no plain name of a file.
    FolderNotBeside,
    /// The folder of programs is the one asked.
    FolderUnchanged,
    /// A setup sheet of a setup that has no operation worked.
    SheetNothingWorked,
    /// A setup sheet asked without the path of an operation it cuts.
    SheetPathMissing {
        /// The operation.
        operation: OperationId,
    },
    /// A sheet of a thickness no sheet has ([`crate::SheetSource::THICKNESS`]).
    ThicknessOutOfRange,
    /// A work offset of 0.
    NoSuchOffset,
    /// No row of the plan of this id, or one of another kind: an operation asked as a manual step.
    NoSuchOperation {
        /// The id asked.
        operation: OperationId,
    },
    /// The run of a setup or a path was stopped: another was asked in its place.
    Stopped,
    /// A cut over the surface of parts has no path.
    Surface {
        /// Why.
        fault: crate::SurfaceFault,
    },
    /// The row of the plan is as asked: nothing to change.
    OperationUnchanged {
        /// The row.
        operation: OperationId,
    },
    /// A change asks the operation to become another kind: a contour stays a contour, a pocket a pocket.
    KindChanged {
        /// The operation.
        operation: OperationId,
    },
    /// Two loops of a contour or a pocket cross: neither is a hole of the other.
    LoopsCross,
    /// An operation names a tool the table of tools does not hold.
    NoSuchTool {
        /// The tool.
        tool: crate::CamToolId,
    },
    /// The tool of an operation is not of a kind that cuts what it asks: a drill along a wall, an end mill down a
    /// hole.
    ToolNotFit,
    /// A tool of the table is taken out while an operation cuts with it.
    ToolInUse {
        /// The tool.
        tool: crate::CamToolId,
        /// The first operation naming it.
        operation: OperationId,
    },
    /// A tool is asked changed to another tool of the table: the same number and the same cutter.
    ToolTwice {
        /// The tool changed.
        tool: crate::CamToolId,
        /// The tool of the table it would be.
        held: crate::CamToolId,
    },
    /// A tool is asked a number another cutter of the table holds: the controller would change the wrong one in.
    NumberHeld {
        /// The number.
        number: u32,
    },
    /// A tool is asked changed to what it is.
    ToolUnchanged {
        /// The tool.
        tool: crate::CamToolId,
    },
    /// The curves of an engraving do not run end to end, or there is none.
    CurvesBroken,
    /// Operations asked to be added as one step, and none among them.
    NothingToAdd,
    /// Copies of an operation fewer than two or more than `most`, or of a step or an angle of no size.
    CopiesBad {
        /// The most copies an operation is laid at.
        most: usize,
    },
    /// A manual step of no words.
    StepBlank,
    /// The words of a manual step are too long.
    StepTooLong {
        /// The most characters they hold.
        most: u32,
    },
    /// The holes of a drilling are of two diameters: one drill makes one.
    HolesOfTwoDiameters,
    /// The drill is wider than a hole it drills.
    DrillWiderThanHole {
        /// The diameter of the drill.
        drill: Length,
        /// The diameter of the hole.
        hole: Length,
    },
    /// A tap is asked of a hole that is not its tap drill: the thread would be torn or left shallow.
    TapNotOfHole {
        /// The nominal diameter of the tap.
        tap: Length,
        /// The diameter of the hole.
        hole: Length,
    },
    /// The holes were taken from no copy the part was brought in as.
    HolesNotOfCopy,
    /// A hole does not run down the Z of the setup.
    HoleNotAlongZ,
    /// The moves of a cycle were not laid for its drawing: a fault of the strategy.
    Moves {
        /// Why, in the toolpath's words.
        moves: qymcad_toolpath::MoveRefusal,
    },
    /// The part an operation cuts is not one its setup machines.
    PartNotInSetup {
        /// The part.
        part: PartCopyId,
        /// The setup.
        setup: SetupId,
    },
    /// The chain was taken from no copy the part was brought in as.
    ChainNotOfCopy,
    /// The chain does not close on itself.
    ChainNotClosed,
    /// The plane of the chain is not square to the axis of the setup: a 2D contour cuts at a level.
    ChainNotLevel,
    /// The face a tool is touched off on cannot be taken.
    TouchFace {
        /// Why.
        fault: TouchFault,
    },
    /// The strategy did not lay the path.
    Path {
        /// Why, in the toolpath's words.
        path: qymcad_toolpath::ProfileRefusal,
    },
    /// The 2D pocket did not lay the path.
    Pocket {
        /// Why, in the toolpath's words.
        pocket: qymcad_toolpath::PocketRefusal,
    },
    /// An outline of a chamfer cut inside is narrower than the cone stands off its edges on both sides.
    ChamferPastOutline {
        /// How far the axis of the cone stands off the edges.
        off: Length,
    },
    /// The V-carving did not lay the path.
    Carve {
        /// Why, in the toolpath's words.
        carve: qymcad_toolpath::CarveRefusal,
    },
    /// The boring did not lay the path.
    Bore {
        /// Why, in the toolpath's words.
        bore: qymcad_toolpath::BoreRefusal,
    },
    /// The thread milling did not lay the path.
    Thread {
        /// Why, in the toolpath's words.
        thread: qymcad_toolpath::ThreadRefusal,
    },
    /// The facing did not lay the path.
    Facing {
        /// Why, in the toolpath's words.
        facing: qymcad_toolpath::FaceRefusal,
    },
    /// The stock of the setup is not laid to be cut in a simulation.
    Block {
        /// Why, in the toolpath's words.
        block: qymcad_toolpath::BlockRefusal,
    },
    /// A value of an operation the toolpath does not take.
    Value {
        /// Why, in the toolpath's words.
        value: InputRefusal,
    },
    /// The section was written by a later version.
    Newer {
        /// Its version.
        found: u32,
        /// The version this build reads.
        reads: u32,
    },
}

/// The words of `key`, `most`, the most allowed, said in them.
fn with_most(key: Key, most: Arg) -> Phrase {
    Phrase::new(key).with("most", most)
}

/// The words of `key`, the `number` it is about said in them.
fn with_number(key: Key, number: u32) -> Phrase {
    Phrase::new(key).with("number", Arg::count(number))
}

/// The words of a chamfer cut `off` past its outline.
fn past_outline(off: Length) -> Phrase {
    Phrase::new(key!("cam-chamfer-past-outline")).with("off", Arg::length(off.mm))
}

impl Said for CamRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            CamRefusal::NothingToImport => Phrase::new(key!("cam-nothing-to-import")),
            CamRefusal::AlreadyImported { .. } => Phrase::new(key!("cam-part-already-imported")),
            CamRefusal::Twice => Phrase::new(key!("cam-part-twice")),
            CamRefusal::NoSuchPart { .. } => Phrase::new(key!("cam-no-such-part")),
            CamRefusal::NotLaid => Phrase::new(key!("cam-part-not-laid")),
            CamRefusal::NoShape => Phrase::new(key!("cam-copy-no-shape")),
            CamRefusal::Unchanged { .. } => Phrase::new(key!("cam-part-unchanged")),
            CamRefusal::Unreadable => Phrase::new(key!("cam-section-unreadable")),
            CamRefusal::Unwritable => Phrase::new(key!("cam-section-unwritable")),
            CamRefusal::NoMoreIds => Phrase::new(key!("cam-no-more-ids")),
            CamRefusal::NoParts => Phrase::new(key!("cam-setup-no-parts")),
            CamRefusal::PartTwiceInSetup { .. } => Phrase::new(key!("cam-setup-part-twice")),
            CamRefusal::NoSuchSetup { .. } => Phrase::new(key!("cam-no-such-setup")),
            CamRefusal::SetupUnchanged { .. } => Phrase::new(key!("cam-setup-unchanged")),
            CamRefusal::OrderUnchanged { .. } => Phrase::new(key!("cam-order-unchanged")),
            CamRefusal::KitEmpty => Phrase::new(key!("cam-kit-empty")),
            CamRefusal::NoChain => Phrase::new(key!("cam-no-chain")),
            CamRefusal::NameBlank => Phrase::new(key!("name-empty")),
            CamRefusal::NoRowsNamed => Phrase::new(key!("cam-no-rows-named")),
            CamRefusal::ChainsAtLevels => Phrase::new(key!("cam-chains-at-levels")),
            CamRefusal::KitNotHeld => Phrase::new(key!("cam-kit-not-held")),
            CamRefusal::KitUnchanged => Phrase::new(key!("cam-kit-unchanged")),
            CamRefusal::PlaceOutOfRange => Phrase::new(key!("cam-setup-place-out-of-range")),
            CamRefusal::PartUnmeasured { .. } => Phrase::new(key!("cam-part-unmeasured")),
            CamRefusal::PartInSetup { .. } => Phrase::new(key!("cam-part-in-setup")),
            CamRefusal::PartCut { .. } => Phrase::new(key!("cam-setup-part-cut")),
            CamRefusal::MarginOutOfRange => Phrase::new(key!("cam-setup-margin-out-of-range")),
            CamRefusal::Stock { fault } => Phrase::new(fault.key()),
            CamRefusal::StockIsPart { .. } => Phrase::new(key!("cam-setup-stock-is-part")),
            CamRefusal::RestNotBefore { .. } => Phrase::new(key!("cam-setup-rest-not-before")),
            CamRefusal::RestAfterUncut { .. } => Phrase::new(key!("cam-rest-after-uncut")),
            CamRefusal::RestCoarse { cell, least } => Phrase::new(key!("cam-rest-coarse"))
                .with("cell", Arg::length(cell.mm))
                .with("least", Arg::length(least.mm)),
            CamRefusal::Rest { rest } => rest.phrase(),
            CamRefusal::ZeroOffParts { .. } => Phrase::new(key!("cam-setup-zero-off-parts")),
            CamRefusal::FaceOffParts { .. } => Phrase::new(key!("cam-setup-face-off-parts")),
            CamRefusal::Fixture { fixture } => fixture.phrase(),
            CamRefusal::NoSuchFixture { .. } => Phrase::new(key!("cam-no-such-fixture")),
            CamRefusal::FixtureUnchanged { .. } => Phrase::new(key!("cam-fixture-unchanged")),
            CamRefusal::PartIsFixture { .. } => Phrase::new(key!("cam-part-is-fixture")),
            CamRefusal::ProgramNumberOutOfRange { number } => with_number(key!("cam-program-number-range"), *number),
            CamRefusal::ProgramEmpty => Phrase::new(key!("cam-program-empty")),
            CamRefusal::SheetNothingWorked => Phrase::new(key!("cam-sheet-nothing-worked")),
            CamRefusal::SheetPathMissing { .. } => Phrase::new(key!("cam-sheet-path-missing")),
            CamRefusal::OperationNotOfSetup { .. } => Phrase::new(key!("cam-program-not-of-setup")),
            CamRefusal::NoSuchProgram { .. } => Phrase::new(key!("cam-program-gone")),
            CamRefusal::ProgramUnchanged { .. } => Phrase::new(key!("cam-program-unchanged")),
            CamRefusal::ProgramSetupChanged { .. } => Phrase::new(key!("cam-program-setup-changed")),
            CamRefusal::FolderNotBeside => Phrase::new(key!("cam-programs-folder-not-beside")),
            CamRefusal::FolderUnchanged => Phrase::new(key!("cam-programs-folder-unchanged")),
            CamRefusal::ThicknessOutOfRange => Phrase::new(key!("cam-sheet-thickness-out-of-range")),
            CamRefusal::NoSuchOffset => Phrase::new(key!("cam-setup-no-such-offset")),
            CamRefusal::NoSuchOperation { .. } => Phrase::new(key!("cam-no-such-operation")),
            CamRefusal::Surface { fault } => fault.phrase(),
            CamRefusal::Stopped => Phrase::new(key!("cam-sim-stopped")),
            CamRefusal::OperationUnchanged { .. } => Phrase::new(key!("cam-operation-unchanged")),
            CamRefusal::KindChanged { .. } => Phrase::new(key!("cam-operation-kind-changed")),
            CamRefusal::LoopsCross => Phrase::new(key!("cam-curves-cross")),
            CamRefusal::NoSuchTool { .. } => Phrase::new(key!("cam-no-such-tool")),
            CamRefusal::ToolNotFit => Phrase::new(key!("cam-tool-not-fit")),
            CamRefusal::ToolInUse { .. } => Phrase::new(key!("cam-tool-in-use")),
            CamRefusal::ToolUnchanged { .. } => Phrase::new(key!("cam-tool-unchanged")),
            CamRefusal::ToolTwice { .. } => Phrase::new(key!("cam-tool-twice")),
            CamRefusal::NumberHeld { number } => with_number(key!("cam-tool-number-held"), *number),
            CamRefusal::NothingToAdd => Phrase::new(key!("cam-nothing-to-add")),
            CamRefusal::CopiesBad { most } => with_most(key!("cam-copies-bad"), Arg::count(*most)),
            CamRefusal::StepBlank => Phrase::new(key!("cam-manual-blank")),
            CamRefusal::StepTooLong { most } => with_most(key!("cam-manual-too-long"), Arg::count(*most)),
            CamRefusal::CurvesBroken => Phrase::new(key!("cam-curves-broken")),
            CamRefusal::HolesOfTwoDiameters => Phrase::new(key!("cam-holes-two-diameters")),
            CamRefusal::DrillWiderThanHole { drill, hole } => Phrase::new(key!("cam-drill-wider-than-hole"))
                .with("drill", Arg::length(drill.mm))
                .with("hole", Arg::length(hole.mm)),
            CamRefusal::TapNotOfHole { tap, hole } => Phrase::new(key!("cam-tap-not-of-hole"))
                .with("tap", Arg::length(tap.mm))
                .with("hole", Arg::length(hole.mm)),
            CamRefusal::HolesNotOfCopy => Phrase::new(key!("cam-holes-not-of-copy")),
            CamRefusal::HoleNotAlongZ => Phrase::new(key!("cam-hole-not-along-z")),
            CamRefusal::Moves { moves } => moves.phrase(),
            CamRefusal::PartNotInSetup { .. } => Phrase::new(key!("cam-part-not-in-setup")),
            CamRefusal::ChainNotOfCopy => Phrase::new(key!("cam-chain-not-of-copy")),
            CamRefusal::ChainNotClosed => Phrase::new(key!("cam-chain-not-closed")),
            CamRefusal::ChainNotLevel => Phrase::new(key!("cam-chain-not-level")),
            CamRefusal::TouchFace { fault } => Phrase::new(fault.key()),
            CamRefusal::Path { path } => path.phrase(),
            CamRefusal::Pocket { pocket } => pocket.phrase(),
            CamRefusal::ChamferPastOutline { off } => past_outline(*off),
            CamRefusal::Carve { carve } => carve.phrase(),
            CamRefusal::Bore { bore } => bore.phrase(),
            CamRefusal::Thread { thread } => thread.phrase(),
            CamRefusal::Facing { facing } => facing.phrase(),
            CamRefusal::Block { block } => block.phrase(),
            CamRefusal::Value { value } => value.phrase(),
            CamRefusal::Newer { found, reads } => Phrase::new(key!("cam-section-newer"))
                .with("found", Arg::count(*found))
                .with("reads", Arg::count(*reads)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CamRefusal::Unchanged { .. }
            | CamRefusal::KitUnchanged
            | CamRefusal::SetupUnchanged { .. }
            | CamRefusal::OrderUnchanged { .. }
            | CamRefusal::OperationUnchanged { .. }
            | CamRefusal::FixtureUnchanged { .. }
            | CamRefusal::ProgramUnchanged { .. }
            | CamRefusal::FolderUnchanged
            | CamRefusal::Stopped => Tone::Info,
            CamRefusal::KitEmpty
            | CamRefusal::KitNotHeld
            | CamRefusal::PlaceOutOfRange
            | CamRefusal::NoChain
            | CamRefusal::NameBlank
            | CamRefusal::NoRowsNamed
            | CamRefusal::ChainsAtLevels
            | CamRefusal::NothingToImport
            | CamRefusal::AlreadyImported { .. }
            | CamRefusal::Twice
            | CamRefusal::NoSuchPart { .. }
            | CamRefusal::NotLaid
            | CamRefusal::NoShape
            | CamRefusal::Newer { .. }
            | CamRefusal::NoParts
            | CamRefusal::PartTwiceInSetup { .. }
            | CamRefusal::NoSuchSetup { .. }
            | CamRefusal::PartUnmeasured { .. }
            | CamRefusal::PartInSetup { .. }
            | CamRefusal::PartCut { .. }
            | CamRefusal::MarginOutOfRange
            | CamRefusal::Stock { .. }
            | CamRefusal::StockIsPart { .. }
            | CamRefusal::RestNotBefore { .. }
            | CamRefusal::RestAfterUncut { .. }
            | CamRefusal::RestCoarse { .. }
            | CamRefusal::ZeroOffParts { .. }
            | CamRefusal::FaceOffParts { .. }
            | CamRefusal::NoSuchFixture { .. }
            | CamRefusal::PartIsFixture { .. }
            | CamRefusal::ProgramNumberOutOfRange { .. }
            | CamRefusal::ProgramEmpty
            | CamRefusal::SheetNothingWorked
            | CamRefusal::SheetPathMissing { .. }
            | CamRefusal::OperationNotOfSetup { .. }
            | CamRefusal::NoSuchProgram { .. }
            | CamRefusal::ProgramSetupChanged { .. }
            | CamRefusal::FolderNotBeside
            | CamRefusal::ThicknessOutOfRange
            | CamRefusal::NoSuchOffset
            | CamRefusal::NoSuchOperation { .. }
            | CamRefusal::PartNotInSetup { .. }
            | CamRefusal::KindChanged { .. }
            | CamRefusal::LoopsCross
            | CamRefusal::NoSuchTool { .. }
            | CamRefusal::ToolNotFit
            | CamRefusal::ToolInUse { .. }
            | CamRefusal::ToolUnchanged { .. }
            | CamRefusal::ToolTwice { .. }
            | CamRefusal::NumberHeld { .. }
            | CamRefusal::NothingToAdd
            | CamRefusal::CopiesBad { .. }
            | CamRefusal::StepBlank
            | CamRefusal::StepTooLong { .. }
            | CamRefusal::CurvesBroken
            | CamRefusal::HolesOfTwoDiameters
            | CamRefusal::DrillWiderThanHole { .. }
            | CamRefusal::TapNotOfHole { .. }
            | CamRefusal::HolesNotOfCopy
            | CamRefusal::HoleNotAlongZ
            | CamRefusal::ChainNotOfCopy
            | CamRefusal::ChainNotClosed
            | CamRefusal::ChainNotLevel
            | CamRefusal::TouchFace { .. }
            | CamRefusal::Value { .. }
            | CamRefusal::ChamferPastOutline { .. } => Tone::Refusal,
            CamRefusal::Surface { fault } => fault.tone(),
            CamRefusal::Fixture { fixture } => fixture.tone(),
            CamRefusal::Path { path } => path.tone(),
            CamRefusal::Pocket { pocket } => pocket.tone(),
            CamRefusal::Carve { carve } => carve.tone(),
            CamRefusal::Bore { bore } => bore.tone(),
            CamRefusal::Thread { thread } => thread.tone(),
            CamRefusal::Facing { facing } => facing.tone(),
            CamRefusal::Moves { moves } => moves.tone(),
            CamRefusal::Block { block } => block.tone(),
            CamRefusal::Rest { rest } => rest.tone(),
            CamRefusal::Unreadable | CamRefusal::Unwritable | CamRefusal::NoMoreIds => Tone::Error,
        }
    }
}

impl Said for FixtureRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            FixtureRefusal::SizeOutOfRange { size, most } => Phrase::new(key!("cam-fixture-size-out-of-range"))
                .with("size", Arg::length(size.mm))
                .with("most", Arg::length(most.mm)),
            FixtureRefusal::TooFar { off } => Phrase::new(key!("cam-fixture-too-far")).with("off", Arg::length(off.mm)),
            FixtureRefusal::InsideStock => Phrase::new(key!("cam-fixture-inside-stock")),
            FixtureRefusal::CopyMachined { .. } => Phrase::new(key!("cam-fixture-copy-machined")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FixtureRefusal::SizeOutOfRange { .. }
            | FixtureRefusal::TooFar { .. }
            | FixtureRefusal::InsideStock
            | FixtureRefusal::CopyMachined { .. } => Tone::Refusal,
        }
    }
}
