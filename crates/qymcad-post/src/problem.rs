//! Why a controller file was not read, and why a program was not written for a controller; how each is said.
//!
//! Two enums for two moments: [`ControllerProblem`] at the boundary, when a file is read (a person's file or a
//! built-in one, by the same reader); [`PostRefusal`] when one operation is written. Nothing is written in part: a
//! refusal means no file.

use qymcad_home::{RonFault, RonPlaced, RonWrong};
use qymcad_phrase::{Arg, Key, Measure, Phrase, Precision, Said, Tone, key};

use crate::template::TemplateFault;
use crate::{ArcPlane, BlockName, CycleName};

/// Which number of a program a format is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberRole {
    /// A coordinate, an arc centre or radius, a cycle level, a tool diameter.
    Axis,
    /// A feed.
    Feed,
    /// A spindle speed.
    Spindle,
    /// The time of a dwell.
    Dwell,
}

impl NumberRole {
    /// The catalogue key of the role's name.
    #[must_use]
    pub(crate) const fn key(self) -> Key {
        match self {
            NumberRole::Axis => key!("post-number-axis"),
            NumberRole::Feed => key!("post-number-feed"),
            NumberRole::Spindle => key!("post-number-spindle"),
            NumberRole::Dwell => key!("post-number-dwell"),
        }
    }
}

impl BlockName {
    /// The catalogue key of the block list's name.
    #[must_use]
    pub(crate) const fn key(self) -> Key {
        match self {
            BlockName::Start => key!("post-block-start"),
            BlockName::SafeStart => key!("post-block-safe-start"),
            BlockName::ToolChange => key!("post-block-tool-change"),
            BlockName::End => key!("post-block-end"),
        }
    }
}

impl ArcPlane {
    /// The catalogue key of the plane's name.
    #[must_use]
    pub(crate) const fn key(self) -> Key {
        match self {
            ArcPlane::Xy => key!("post-plane-xy"),
            ArcPlane::Xz => key!("post-plane-xz"),
            ArcPlane::Yz => key!("post-plane-yz"),
        }
    }
}

impl CycleName {
    /// The catalogue key of the cycle's name.
    #[must_use]
    pub(crate) const fn key(self) -> Key {
        match self {
            CycleName::Drill => key!("post-cycle-drill"),
            CycleName::DrillDwell => key!("post-cycle-drill-dwell"),
            CycleName::Peck => key!("post-cycle-peck"),
            CycleName::ChipBreak => key!("post-cycle-chip-break"),
            CycleName::Tap => key!("post-cycle-tap"),
            CycleName::TapLeft => key!("post-cycle-tap-left"),
            CycleName::FeedOut => key!("post-cycle-feed-out"),
            CycleName::FeedOutDwell => key!("post-cycle-feed-out-dwell"),
        }
    }
}

/// Which coolant a program asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoolantName {
    /// Flood.
    Flood,
    /// Mist.
    Mist,
}

impl CoolantName {
    /// The catalogue key of the coolant's name.
    #[must_use]
    pub(crate) const fn key(self) -> Key {
        match self {
            CoolantName::Flood => key!("post-coolant-flood"),
            CoolantName::Mist => key!("post-coolant-mist"),
        }
    }
}

/// Why a controller file was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum ControllerProblem {
    /// A folder was given where a controller is one file.
    NotAFile,
    /// The file is larger than any controller.
    TooBig {
        /// The largest controller file read, in bytes.
        limit: u64,
    },
    /// The file is not text.
    NotText,
    /// The text is not a controller in RON (a field misspelt, a value of the wrong kind, a field missing).
    NotRon {
        /// The line of the fault, from 1.
        line: usize,
        /// The column of the fault, from 1.
        column: usize,
        /// What is wrong there.
        wrong: RonWrong,
    },
    /// The id is empty, holds a control character, or has spaces at its ends.
    BadId,
    /// The extension is empty or holds a character other than a letter or a digit.
    BadExtension,
    /// The names of the files begin with less than two Latin letters, or are held too short for the place and the name
    /// of an operation.
    BadFileName,
    /// A number format asks more than six decimals, or a limit of no digits before the point.
    BadNumberFormat {
        /// Which format.
        role: NumberRole,
    },
    /// A block template does not read.
    BadTemplate {
        /// Which list.
        block: BlockName,
        /// The place of the line in the list, from 0.
        line: usize,
        /// Why.
        fault: TemplateFault,
    },
    /// The call of a drilling cycle does not read, or names a value the cycle has none of.
    BadCycleCall {
        /// Which cycle.
        cycle: CycleName,
        /// Why.
        fault: TemplateFault,
    },
    /// The widest arc of one block is not above 0 and at most 360 degrees.
    SweepOutOfRange,
    /// The sag of arcs written as lines is not above zero.
    SagNotPositive,
    /// Line numbers with a step of zero, or a first number past the highest.
    BadLineNumbers,
    /// A program number padded to more than ten digits, or a highest number of zero.
    BadProgramNumber,
    /// The replacement of a refused comment character is not printable ASCII, or is itself refused.
    BadReplacement,
    /// The numbered or coded offsets past the standard ones count zero, or their numbers run past 65535.
    BadOffsets,
}

impl ControllerProblem {
    /// The catalogue key of the problem.
    #[must_use]
    pub(crate) const fn key(&self) -> Key {
        match self {
            ControllerProblem::NotAFile => key!("post-controller-not-a-file"),
            ControllerProblem::TooBig { .. } => key!("post-controller-too-big"),
            ControllerProblem::NotText => key!("post-controller-not-text"),
            ControllerProblem::NotRon { .. } => key!("post-controller-not-ron"),
            ControllerProblem::BadId => key!("post-controller-bad-id"),
            ControllerProblem::BadExtension => key!("post-controller-bad-extension"),
            ControllerProblem::BadFileName => key!("post-controller-bad-file-name"),
            ControllerProblem::BadNumberFormat { .. } => key!("post-controller-bad-number-format"),
            ControllerProblem::BadTemplate { fault, .. } => match fault {
                TemplateFault::Unclosed { .. } => key!("post-controller-template-unclosed"),
                TemplateFault::StrayBrace { .. } => key!("post-controller-template-stray-brace"),
                TemplateFault::Unknown { .. } => key!("post-controller-template-unknown"),
            },
            ControllerProblem::BadCycleCall { fault, .. } => match fault {
                TemplateFault::Unclosed { .. } => key!("post-controller-call-unclosed"),
                TemplateFault::StrayBrace { .. } => key!("post-controller-call-stray-brace"),
                TemplateFault::Unknown { .. } => key!("post-controller-call-unknown"),
            },
            ControllerProblem::SweepOutOfRange => key!("post-controller-sweep-out-of-range"),
            ControllerProblem::SagNotPositive => key!("post-controller-sag-not-positive"),
            ControllerProblem::BadLineNumbers => key!("post-controller-bad-line-numbers"),
            ControllerProblem::BadProgramNumber => key!("post-controller-bad-program-number"),
            ControllerProblem::BadReplacement => key!("post-controller-bad-replacement"),
            ControllerProblem::BadOffsets => key!("post-controller-bad-offsets"),
        }
    }
}

impl From<RonFault> for ControllerProblem {
    fn from(fault: RonFault) -> ControllerProblem {
        match fault {
            RonFault::TooBig { limit } => ControllerProblem::TooBig { limit },
            RonFault::NotText => ControllerProblem::NotText,
            RonFault::NotRon(RonPlaced { line, column, wrong }) => ControllerProblem::NotRon { line, column, wrong },
        }
    }
}

impl Said for ControllerProblem {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            ControllerProblem::TooBig { limit } => phrase.with("limit", Arg::count(*limit)),
            ControllerProblem::NotRon { line, column, wrong } => {
                phrase.with("line", Arg::count(*line)).with("column", Arg::count(*column)).with("wrong", wrong.said())
            }
            ControllerProblem::BadNumberFormat { role } => phrase.with("role", word_of(role.key())),
            ControllerProblem::BadTemplate { block, line, fault } => {
                let phrase = phrase.with("block", word_of(block.key())).with("line", Arg::place(*line));
                faulted(phrase, fault)
            }
            ControllerProblem::BadCycleCall { cycle, fault } => {
                faulted(phrase.with("cycle", word_of(cycle.key())), fault)
            }
            ControllerProblem::NotAFile
            | ControllerProblem::NotText
            | ControllerProblem::BadId
            | ControllerProblem::BadExtension
            | ControllerProblem::BadFileName
            | ControllerProblem::SweepOutOfRange
            | ControllerProblem::SagNotPositive
            | ControllerProblem::BadLineNumbers
            | ControllerProblem::BadProgramNumber
            | ControllerProblem::BadReplacement
            | ControllerProblem::BadOffsets => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ControllerProblem::NotAFile
            | ControllerProblem::TooBig { .. }
            | ControllerProblem::NotText
            | ControllerProblem::NotRon { .. }
            | ControllerProblem::BadId
            | ControllerProblem::BadExtension
            | ControllerProblem::BadFileName
            | ControllerProblem::BadNumberFormat { .. }
            | ControllerProblem::BadTemplate { .. }
            | ControllerProblem::BadCycleCall { .. }
            | ControllerProblem::SweepOutOfRange
            | ControllerProblem::SagNotPositive
            | ControllerProblem::BadLineNumbers
            | ControllerProblem::BadProgramNumber
            | ControllerProblem::BadReplacement
            | ControllerProblem::BadOffsets => Tone::Refusal,
        }
    }
}

/// `phrase` with where the braces of a text do not read, or the name that is not on its list.
fn faulted(phrase: Phrase, fault: &TemplateFault) -> Phrase {
    match fault {
        TemplateFault::Unclosed { at } | TemplateFault::StrayBrace { at } => phrase.with("at", Arg::place(*at)),
        TemplateFault::Unknown { name } => phrase.with("name", Arg::Text(name.clone())),
    }
}

/// Why a program was not written for a controller. No file is written in part.
#[derive(Clone, Debug, PartialEq)]
pub enum PostRefusal {
    /// An arc in a plane the controller does not turn arcs in, or a controller that writes no arcs, with no fallback
    /// to lines.
    ArcNotWritable {
        /// The plane of the arc.
        plane: ArcPlane,
    },
    /// An arc cut into more pieces than one program takes (a tiny sag on a large arc).
    ArcTooManyPieces {
        /// The most pieces one arc is cut into.
        most: u32,
    },
    /// The program breaks the order its language keeps: a motion that needs to know where the tool stands before
    /// any move told it, a fed move before the feeds, an arc of no radius in the units of the program. A program
    /// from [`qymcad_toolpath::ProgramWriter`] keeps that order: a fault of its writer.
    OutOfOrder,
    /// A cycle the controller does not run, with no fallback to moves.
    CycleNotWritable {
        /// The cycle.
        cycle: CycleName,
    },
    /// A number the controller's format cannot write: too many digits before the point, or past any coordinate.
    NumberOutOfFormat {
        /// Which number.
        role: NumberRole,
        /// The value in program units.
        value: f64,
    },
    /// A line longer than the controller reads.
    LineTooLong {
        /// The place of the line in the file, from 0.
        line: usize,
        /// Its length in characters.
        length: usize,
        /// The longest the controller reads.
        max: u32,
    },
    /// More blocks than the line numbers count, on a controller that does not start them again.
    LineNumbersExhausted {
        /// The highest number.
        max: u32,
    },
    /// A program number past the highest the controller takes.
    ProgramNumberOutOfFormat {
        /// The number asked.
        number: u32,
        /// The highest the controller takes.
        max: u32,
    },
    /// A coolant the controller has no word for.
    CoolantNotWritable {
        /// The coolant.
        coolant: CoolantName,
    },
    /// A work offset past the ones the controller has.
    OffsetNotWritable {
        /// The offset, from 1 (`G54`).
        index: u16,
    },
    /// A block template names the tool, and the program changes no tool.
    NoTool {
        /// The list of the template.
        block: BlockName,
    },
    /// A block template names the spindle speed, and the program turns no spindle after it.
    NoSpindleSpeed {
        /// The list of the template.
        block: BlockName,
    },
    /// The program asks cutter compensation of a controller that does not offset by the radius of the tool.
    CompensationNotRead,
    /// Cutter compensation goes on or off along a feed too short to move an axis by one digit of the controller.
    CompensationNoRoom,
}

impl PostRefusal {
    /// The catalogue key of the refusal.
    #[must_use]
    pub(crate) const fn key(&self) -> Key {
        match self {
            PostRefusal::ArcNotWritable { .. } => key!("post-refused-arc-not-writable"),
            PostRefusal::ArcTooManyPieces { .. } => key!("post-refused-arc-too-many-pieces"),
            PostRefusal::OutOfOrder => key!("post-refused-out-of-order"),
            PostRefusal::CycleNotWritable { .. } => key!("post-refused-cycle-not-writable"),
            PostRefusal::NumberOutOfFormat { .. } => key!("post-refused-number-out-of-format"),
            PostRefusal::LineTooLong { .. } => key!("post-refused-line-too-long"),
            PostRefusal::LineNumbersExhausted { .. } => key!("post-refused-line-numbers-exhausted"),
            PostRefusal::ProgramNumberOutOfFormat { .. } => key!("post-refused-program-number"),
            PostRefusal::CoolantNotWritable { .. } => key!("post-refused-coolant-not-writable"),
            PostRefusal::OffsetNotWritable { .. } => key!("post-refused-offset-not-writable"),
            PostRefusal::NoTool { .. } => key!("post-refused-no-tool"),
            PostRefusal::NoSpindleSpeed { .. } => key!("post-refused-no-spindle-speed"),
            PostRefusal::CompensationNotRead => key!("post-refused-compensation-not-read"),
            PostRefusal::CompensationNoRoom => key!("post-refused-compensation-no-room"),
        }
    }
}

/// A plain number of a refusal, shown with three decimals.
fn number(value: f64) -> Arg {
    Arg::Number(Measure { value, precision: Precision::Thousandths })
}

/// A nested phrase of `key`.
fn word_of(key: Key) -> Arg {
    Arg::Phrase(Box::new(Phrase::new(key)))
}

impl Said for PostRefusal {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            PostRefusal::ArcNotWritable { plane } => phrase.with("plane", word_of(plane.key())),
            PostRefusal::ArcTooManyPieces { most } => phrase.with("most", Arg::count(*most)),
            PostRefusal::CycleNotWritable { cycle } => phrase.with("cycle", word_of(cycle.key())),
            PostRefusal::NumberOutOfFormat { role, value } => {
                phrase.with("role", word_of(role.key())).with("value", number(*value))
            }
            PostRefusal::LineTooLong { line, length, max } => {
                phrase.with("line", Arg::place(*line)).with("length", Arg::count(*length)).with("max", Arg::count(*max))
            }
            PostRefusal::LineNumbersExhausted { max } => phrase.with("max", Arg::count(*max)),
            PostRefusal::ProgramNumberOutOfFormat { number: asked, max } => {
                phrase.with("number", Arg::count(*asked)).with("max", Arg::count(*max))
            }
            PostRefusal::CoolantNotWritable { coolant } => phrase.with("coolant", word_of(coolant.key())),
            PostRefusal::OffsetNotWritable { index } => phrase.with("index", Arg::count(*index)),
            PostRefusal::NoTool { block } | PostRefusal::NoSpindleSpeed { block } => {
                phrase.with("block", word_of(block.key()))
            }
            PostRefusal::OutOfOrder | PostRefusal::CompensationNotRead | PostRefusal::CompensationNoRoom => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            PostRefusal::ArcNotWritable { .. }
            | PostRefusal::ArcTooManyPieces { .. }
            | PostRefusal::CycleNotWritable { .. }
            | PostRefusal::NumberOutOfFormat { .. }
            | PostRefusal::LineTooLong { .. }
            | PostRefusal::LineNumbersExhausted { .. }
            | PostRefusal::ProgramNumberOutOfFormat { .. }
            | PostRefusal::CoolantNotWritable { .. }
            | PostRefusal::OffsetNotWritable { .. }
            | PostRefusal::NoTool { .. }
            | PostRefusal::NoSpindleSpeed { .. }
            | PostRefusal::CompensationNotRead
            | PostRefusal::CompensationNoRoom => Tone::Refusal,
            PostRefusal::OutOfOrder => Tone::Error,
        }
    }
}
