//! Why a change of the CAM section, or its bytes, are refused, in named variants. The one job owned here: every
//! refusal of the section reaches the person in words ([`Said`], exhaustive).

use qymcad_math::Length;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use qymcad_toolpath::InputRefusal;

use crate::{OperationId, PartCopyId, SetupId};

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
    /// A margin below zero, past a metre or not a number.
    MarginOutOfRange,
    /// A sheet of a thickness no sheet has ([`crate::SheetSource::THICKNESS`]).
    ThicknessOutOfRange,
    /// A work offset of 0.
    NoSuchOffset,
    /// No row of the plan of this id, or one of another kind: an operation asked as a manual step.
    NoSuchOperation {
        /// The id asked.
        operation: OperationId,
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

impl Said for CamRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            CamRefusal::NothingToImport => Phrase::new(key!("cam-nothing-to-import")),
            CamRefusal::AlreadyImported { .. } => Phrase::new(key!("cam-part-already-imported")),
            CamRefusal::Twice => Phrase::new(key!("cam-part-twice")),
            CamRefusal::NoSuchPart { .. } => Phrase::new(key!("cam-no-such-part")),
            CamRefusal::NoShape => Phrase::new(key!("cam-copy-no-shape")),
            CamRefusal::Unchanged { .. } => Phrase::new(key!("cam-part-unchanged")),
            CamRefusal::Unreadable => Phrase::new(key!("cam-section-unreadable")),
            CamRefusal::Unwritable => Phrase::new(key!("cam-section-unwritable")),
            CamRefusal::NoMoreIds => Phrase::new(key!("cam-no-more-ids")),
            CamRefusal::NoParts => Phrase::new(key!("cam-setup-no-parts")),
            CamRefusal::PartTwiceInSetup { .. } => Phrase::new(key!("cam-setup-part-twice")),
            CamRefusal::NoSuchSetup { .. } => Phrase::new(key!("cam-no-such-setup")),
            CamRefusal::SetupUnchanged { .. } => Phrase::new(key!("cam-setup-unchanged")),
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
            CamRefusal::ThicknessOutOfRange => Phrase::new(key!("cam-sheet-thickness-out-of-range")),
            CamRefusal::NoSuchOffset => Phrase::new(key!("cam-setup-no-such-offset")),
            CamRefusal::NoSuchOperation { .. } => Phrase::new(key!("cam-no-such-operation")),
            CamRefusal::OperationUnchanged { .. } => Phrase::new(key!("cam-operation-unchanged")),
            CamRefusal::KindChanged { .. } => Phrase::new(key!("cam-operation-kind-changed")),
            CamRefusal::LoopsCross => Phrase::new(key!("cam-curves-cross")),
            CamRefusal::NoSuchTool { .. } => Phrase::new(key!("cam-no-such-tool")),
            CamRefusal::ToolNotFit => Phrase::new(key!("cam-tool-not-fit")),
            CamRefusal::ToolInUse { .. } => Phrase::new(key!("cam-tool-in-use")),
            CamRefusal::ToolUnchanged { .. } => Phrase::new(key!("cam-tool-unchanged")),
            CamRefusal::ToolTwice { .. } => Phrase::new(key!("cam-tool-twice")),
            CamRefusal::NumberHeld { number } => {
                Phrase::new(key!("cam-tool-number-held")).with("number", Arg::count(*number))
            }
            CamRefusal::NothingToAdd => Phrase::new(key!("cam-nothing-to-add")),
            CamRefusal::StepBlank => Phrase::new(key!("cam-manual-blank")),
            CamRefusal::StepTooLong { most } => {
                Phrase::new(key!("cam-manual-too-long")).with("most", Arg::count(*most))
            }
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
            CamRefusal::Path { path } => path.phrase(),
            CamRefusal::Pocket { pocket } => pocket.phrase(),
            CamRefusal::ChamferPastOutline { off } => {
                Phrase::new(key!("cam-chamfer-past-outline")).with("off", Arg::length(off.mm))
            }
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
            | CamRefusal::OperationUnchanged { .. } => Tone::Info,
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
            | CamRefusal::NoShape
            | CamRefusal::Newer { .. }
            | CamRefusal::NoParts
            | CamRefusal::PartTwiceInSetup { .. }
            | CamRefusal::NoSuchSetup { .. }
            | CamRefusal::PartUnmeasured { .. }
            | CamRefusal::PartInSetup { .. }
            | CamRefusal::PartCut { .. }
            | CamRefusal::MarginOutOfRange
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
            | CamRefusal::Value { .. }
            | CamRefusal::ChamferPastOutline { .. } => Tone::Refusal,
            CamRefusal::Path { path } => path.tone(),
            CamRefusal::Pocket { pocket } => pocket.tone(),
            CamRefusal::Carve { carve } => carve.tone(),
            CamRefusal::Bore { bore } => bore.tone(),
            CamRefusal::Thread { thread } => thread.tone(),
            CamRefusal::Facing { facing } => facing.tone(),
            CamRefusal::Moves { moves } => moves.tone(),
            CamRefusal::Block { block } => block.tone(),
            CamRefusal::Unreadable | CamRefusal::Unwritable | CamRefusal::NoMoreIds => Tone::Error,
        }
    }
}
