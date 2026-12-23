//! The shape of a controller file: every record and switch a controller description holds, as RON writes it.
//!
//! One job: the vocabulary of the sixteen ways controllers differ, each a named record or an
//! enum with named variants - never a `bool`. The fields that need a check (a number format, a template, an angle, a
//! character) are read here as written and checked into their own types by [`crate::Controller::parse`]; everything
//! else is taken as it stands, because the enum already holds only what is meant.
//!
//! The sixteen ways, numbered as the notes of the fields name them (axis N), and their fields:
//!
//! | axis | field |
//! | --- | --- |
//! | 1 start and end of the file | `program.tape`, `program.number`, `blocks.start`, `blocks.safe_start`, `blocks.end` |
//! | 2 line numbers | `program.line_numbers` |
//! | 3 comments | `comments` |
//! | 4 units | `units` |
//! | 5 arcs and planes | `arcs` |
//! | 6 drilling cycles | `cycles` |
//! | 7 tool change | `blocks.tool_change`, `tool_change.first_move` |
//! | 8 tool length offset | `tool_change.length` |
//! | 9 spindle and dwell | `spindle`, `dwell` |
//! | 10 coolant | `coolant` |
//! | 11 work offsets | `offsets` |
//! | 12 number format | `numbers` |
//! | 13 modal words | `modal` |
//! | 14 spacing, line end, line length | `program.spacing`, `program.line_end`, `program.max_line` |
//! | 15 file extension and name | `extension`, `program.file_name` |
//! | 16 return at the end | `blocks.end` (a template: `G28`, `G53 G0 Z0`, `G30` are data) |
//!
//! Besides the sixteen: `distance` (absolute or incremental) and `motion` (the words of the four motions).

use serde::{Deserialize, Serialize};

use crate::NumberSpec;

/// A whole controller file.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename = "Controller")]
pub(crate) struct ControllerFile {
    /// The stable id a machine names the controller by (`router-1`).
    pub(crate) id: String,
    /// The name shown in lists (`Router controller 1.1`).
    pub(crate) name: String,
    /// The extension of a written file, without the dot (axis 15).
    pub(crate) extension: String,
    /// The frame of the file: tape marks, O-word, line numbers, spacing, line end, line length.
    pub(crate) program: ProgramShape,
    /// The number formats of the words (axis 12).
    pub(crate) numbers: Numbers,
    /// The words of the units (axis 4).
    pub(crate) units: UnitWords,
    /// Absolute or incremental coordinates.
    pub(crate) distance: Distance,
    /// The words of the four motions.
    pub(crate) motion: MotionWords,
    /// Which words repeat when unchanged (axis 13).
    pub(crate) modal: Modal,
    /// How arcs are written (axis 5).
    pub(crate) arcs: ArcsFile,
    /// Which drilling cycles the controller runs itself (axis 6).
    pub(crate) cycles: CyclesFile,
    /// What the engine does around a tool change (axes 7 and 8).
    pub(crate) tool_change: ToolChangeRule,
    /// The spindle words (axis 9).
    pub(crate) spindle: SpindleWords,
    /// The coolant words (axis 10).
    pub(crate) coolant: CoolantWords,
    /// The dwell word (axis 9).
    pub(crate) dwell: DwellWord,
    /// How comments are written (axis 3).
    pub(crate) comments: CommentsFile,
    /// The work offsets the controller has (axis 11).
    pub(crate) offsets: Offsets,
    /// The block templates (axes 1, 7, 16).
    pub(crate) blocks: BlocksFile,
    /// Whether and by what words the controller offsets the path by the radius of the tool (axis 17); a file that does
    /// not say is one that does not.
    #[serde(default)]
    pub(crate) compensation: CompensationFile,
}

/// Whether and by what words a controller offsets the path by the radius of the tool (`G41`/`G42` ... `G40`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum CompensationFile {
    /// It does not: a program that asks it is refused.
    #[default]
    NotRead,
    /// It does, by these words.
    Words {
        /// The word of compensation to the left of the motion (`G41`).
        left: String,
        /// The word of compensation to the right (`G42`).
        right: String,
        /// The word that turns it off (`G40`).
        off: String,
        /// How the register of the radius is named.
        register: RegisterWord,
    },
}

/// How the register of the radius of a tool is named on the block compensation goes on in.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum RegisterWord {
    /// By a letter and the number of the tool (`D3`).
    Letter(String),
    /// Not at all: the tool change chose it with the tool (`T3 D1`).
    WithTool,
}

/// The frame of a file.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProgramShape {
    /// Whether `%` opens and closes the file.
    pub(crate) tape: Tape,
    /// Whether and how the program number is written.
    pub(crate) number: ProgramNumber,
    /// Whether blocks are numbered.
    pub(crate) line_numbers: LineNumbersFile,
    /// The longest line the controller reads, in characters without the line end; none for no limit.
    pub(crate) max_line: Option<u32>,
    /// Whether words are parted by a space.
    pub(crate) spacing: Spacing,
    /// The end of a line.
    pub(crate) line_end: LineEnd,
    /// Which names the controller takes for a program; a file that does not say is of one that takes any.
    #[serde(default)]
    pub(crate) file_name: FileNameFile,
}

/// Which names a controller takes for a program kept as a file (axis 15).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) enum FileNameFile {
    /// Any the disk of the controller holds: the file is named as the operation is.
    #[default]
    Any,
    /// Latin letters, digits and `_` alone, begun by letters, to a length: `OP01_Contour_1`.
    Identifier {
        /// The letters every name begins with (`OP`): two or more Latin ones, so a name never begins with the digits
        /// of its place.
        begin: String,
        /// The most characters of a name, without the extension.
        max: u8,
    },
}

/// Whether `%` opens and closes the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Tape {
    /// No marks.
    NoMarks,
    /// `%` on the first and on the last line.
    Percent,
}

/// Whether and how the program number is written, on its own line after the opening mark, never numbered.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum ProgramNumber {
    /// No program number.
    NotWritten,
    /// A word such as `O1001`.
    Word {
        /// The letter (`O`).
        letter: String,
        /// The digits the number is padded to with zeros (`4` -> `O0012`).
        digits: u8,
        /// The highest number the controller takes.
        max: u32,
        /// Whether the program name follows as a comment on the same line.
        name: NameOnNumber,
    },
}

/// Whether the program name follows the program number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum NameOnNumber {
    /// `O1001 (CONTOUR)`.
    Comment,
    /// `O1001`.
    Bare,
}

/// Whether blocks are numbered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum LineNumbersFile {
    /// No numbers.
    Off,
    /// `N10`, `N20`, ...
    On {
        /// The letter (`N`).
        letter: String,
        /// The first number.
        start: u32,
        /// The step between numbers, above zero.
        step: u32,
        /// The highest number the controller reads.
        max: u32,
        /// The digits a number is padded to with zeros; 0 for none.
        width: u8,
        /// What comes after the highest number.
        past_max: PastMax,
    },
}

/// What the numbering does past its highest number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum PastMax {
    /// Starts again from the first number.
    Wrap,
    /// Refuses the program.
    Refuse,
}

/// Whether words are parted by a space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spacing {
    /// `G1 X10 Y5`.
    Spaced,
    /// `G1X10Y5`.
    Packed,
}

/// The end of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineEnd {
    /// `\n`.
    Lf,
    /// `\r\n`.
    CrLf,
}

/// The number formats of the words.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Numbers {
    /// X, Y, Z, the arc centre I, J, K and R, the cycle levels R and Q, and the tool diameter.
    pub(crate) axis: NumberSpec,
    /// F.
    pub(crate) feed: NumberSpec,
    /// S.
    pub(crate) spindle: NumberSpec,
    /// The time of a dwell, in the unit of the dwell word.
    pub(crate) dwell: NumberSpec,
}

/// The words of the units.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum UnitWords {
    /// A word for each (`G21` / `G20`; `G71` / `G70` on some).
    Words {
        /// Millimetres.
        metric: String,
        /// Inches.
        inch: String,
    },
    /// The controller reads no units word: `{units}` is empty.
    Omitted,
}

/// Absolute or incremental coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Distance {
    /// `G90`: every coordinate is a place.
    Absolute,
    /// `G91`: every coordinate is a step from the place before.
    Incremental,
}

/// The words of the four motions.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MotionWords {
    /// `G0`.
    pub(crate) rapid: String,
    /// `G1`.
    pub(crate) linear: String,
    /// `G2`.
    pub(crate) clockwise: String,
    /// `G3`.
    pub(crate) counter: String,
}

/// Which words repeat when unchanged.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Modal {
    /// The motion word.
    pub(crate) motion: Repeat,
    /// The feed.
    pub(crate) feed: Repeat,
    /// The coordinates of a straight move.
    pub(crate) axes: Repeat,
}

/// Whether a word is written again when its value has not changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Repeat {
    /// Only when it changed.
    WhenChanged,
    /// In every block that may carry it.
    Every,
}

/// How arcs are written, as the file says it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ArcsFile {
    /// How the centre is given.
    pub(crate) centre: ArcCentre,
    /// The planes the controller turns arcs in.
    pub(crate) planes: Vec<ArcPlane>,
    /// The widest arc one block may turn, in degrees, above 0 and at most 360.
    pub(crate) max_sweep_deg: f64,
    /// What happens to an arc the controller cannot write.
    pub(crate) fallback: ArcFallbackFile,
}

/// How the centre of an arc is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArcCentre {
    /// `I J K` from the start of the arc: the norm.
    Incremental,
    /// `I J K` as a place (`G90.1`).
    Absolute,
    /// `R`, the radius; every arc is cut into pieces of at most a quarter turn, where the rounding of an end moves the
    /// centre R names by no more than the rounding itself.
    Radius,
    /// The controller writes no arcs: every arc goes to the fallback.
    NotWritten,
}

/// A plane an arc turns in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ArcPlane {
    /// `G17`.
    Xy,
    /// `G18`.
    Xz,
    /// `G19`.
    Yz,
}

/// What happens to an arc the controller cannot write, as the file says it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub(crate) enum ArcFallbackFile {
    /// The program is refused.
    Refuse,
    /// The arc is written as straight moves whose chords stand off the arc by at most `sag_mm`.
    Lines {
        /// The largest distance of a chord from the arc, in millimetres, above zero.
        sag_mm: f64,
    },
}

/// Which drilling cycles the controller runs itself, as the file says it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CyclesFile {
    /// How a cycle of the controller is written; a file that does not say writes words.
    #[serde(default)]
    pub(crate) written: CycleForm,
    /// The cycles the controller runs, each with its word or its call.
    pub(crate) native: Vec<NativeCycle>,
    /// What happens to a cycle not on the list.
    pub(crate) otherwise: CycleFallback,
    /// The words of the level the tool returns to between holes.
    pub(crate) back_to: BackToWords,
    /// The word that ends a cycle (`G80`, `MCALL`).
    pub(crate) cancel: String,
    /// Whether every hole after the first repeats Z, R, Q and F (`Every`, as some controllers want) or only the place
    /// that changed.
    pub(crate) points: Repeat,
}

/// How a drilling cycle of the controller is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) enum CycleForm {
    /// By a word and letters: `G98 G83 X10 Y10 Z-5 R1 Q3 F100`.
    #[default]
    Words,
    /// By a call in force until its cancel word: `MCALL CYCLE81(10,1,0,-5)`, then the place of every hole.
    Calls,
}

/// A cycle the controller runs, and its word.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NativeCycle {
    /// Which cycle.
    pub(crate) kind: CycleName,
    /// Its word (`G83`); of a controller that writes calls the whole call, its values between braces
    /// ([`crate::CycleValue`]).
    pub(crate) code: String,
    /// The word written with the speed in a block of its own before the cycle, where the controller asks it: `M29` of
    /// a rigid tapping on Fanuc.
    #[serde(default)]
    pub(crate) spindle_word: Option<String>,
}

/// A drilling cycle by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum CycleName {
    /// Feed to the bottom, rapid out (`G81`).
    Drill,
    /// Feed to the bottom, dwell, rapid out (`G82`).
    DrillDwell,
    /// Peck, rapid out to the retract level after each peck (`G83`).
    Peck,
    /// Peck, back off a little after each peck to break the chip (`G73`).
    ChipBreak,
    /// A right-hand tap: feed in at a pitch a turn, the spindle turned back at the bottom, feed out (`G84`).
    Tap,
    /// A left-hand tap (`G74`).
    TapLeft,
    /// Feed to the bottom, feed out: a reamer (`G85`).
    FeedOut,
    /// Feed to the bottom, dwell, feed out (`G89`).
    FeedOutDwell,
}

/// What happens to a cycle the controller does not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum CycleFallback {
    /// Written as the rapid and straight moves the cycle stands for.
    Expand,
    /// The program is refused.
    Refuse,
}

/// The words of the level the tool returns to between holes.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BackToWords {
    /// To the level the cycle started at (`G98`).
    pub(crate) initial: String,
    /// To the retract level R (`G99`).
    pub(crate) retract: String,
}

/// What the engine does around a tool change.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ToolChangeRule {
    /// How the first rapid after a change is written.
    pub(crate) first_move: FirstMove,
    /// How the tool length is taken.
    pub(crate) length: ToolLength,
}

/// How the first rapid after a tool change is written: the tool stands where the change left it, which nobody here
/// knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FirstMove {
    /// As the program has it.
    AsWritten,
    /// X and Y first, then Z in a block of its own: a changer leaves the tool up at the top of Z, so it is not lowered
    /// over an unknown place.
    XyThenZ,
    /// Z first, then X and Y in a block of its own: a tool changed by hand stands low over the work, so it goes up to
    /// the clearance before it crosses the stock.
    ZThenXy,
}

/// How the tool length is taken.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum ToolLength {
    /// By the tool change block itself, or not at all: the engine writes nothing.
    ByBlocks,
    /// A word on the first block after a change that moves Z: `G0 G43 Z5. H1`.
    WithFirstZ {
        /// The word (`G43`).
        code: String,
        /// The letter of the offset number (`H`), followed by the tool number.
        letter: String,
    },
}

/// The spindle words.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SpindleWords {
    /// Clockwise (`M3`).
    pub(crate) clockwise: String,
    /// Counter-clockwise (`M4`).
    pub(crate) counter: String,
    /// Stop (`M5`).
    pub(crate) stop: String,
    /// Whether the speed comes before the turn.
    pub(crate) order: SpindleOrder,
}

/// Whether the speed comes before the turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum SpindleOrder {
    /// `S18000 M3`.
    SpeedFirst,
    /// `M3 S18000`.
    TurnFirst,
}

/// The coolant words.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CoolantWords {
    /// Flood (`M8`); none where the controller has no flood.
    pub(crate) flood: Option<String>,
    /// Mist (`M7`); none where the controller has no mist.
    pub(crate) mist: Option<String>,
    /// Off (`M9`).
    pub(crate) off: String,
}

/// The dwell word.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DwellWord {
    /// The word (`G4`).
    pub(crate) code: String,
    /// The letter of the time (`P`; `S` on Marlin).
    pub(crate) letter: String,
    /// The unit of the time.
    pub(crate) unit: DwellUnit,
}

/// The unit of the time of a dwell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum DwellUnit {
    /// Seconds.
    Seconds,
    /// Milliseconds.
    Milliseconds,
}

/// How comments are written, as the file says it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CommentsFile {
    /// The marks around a comment.
    pub(crate) style: CommentStyle,
    /// Whether the text is upper-cased.
    pub(crate) case: CommentCase,
    /// Which characters may stand in a comment.
    pub(crate) charset: Charset,
    /// Characters refused inside a comment (`()` inside parentheses).
    pub(crate) forbidden: String,
    /// The one character a refused character is written as.
    pub(crate) replacement: char,
}

impl CommentsFile {
    /// Whether the controller reads `character` in a comment.
    pub(crate) fn reads(&self, character: char) -> bool {
        let in_set = match self.charset {
            Charset::Ascii => character.is_ascii() && !character.is_ascii_control(),
            Charset::Any => !character.is_control(),
        };
        in_set && !self.forbidden.contains(character)
    }
}

/// The marks around a comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommentStyle {
    /// `(text)`.
    Parens,
    /// `; text`.
    Semicolon,
    /// No comments: every comment line and the name after the program number are left out.
    Omitted,
}

/// Whether the text of a comment is upper-cased.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum CommentCase {
    /// As the program has it.
    AsWritten,
    /// Upper case.
    Upper,
}

/// Which characters may stand in a comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Charset {
    /// Printable ASCII: a Cyrillic letter is written in Latin letters, anything else becomes the replacement.
    Ascii,
    /// Any character but a control one.
    Any,
}

/// The work offsets the controller has.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Offsets {
    /// The words of offsets 1, 2, ... (`G54` ... `G59`, then `G59.1` ... on some).
    pub(crate) standard: Vec<String>,
    /// The offsets past the standard ones.
    pub(crate) extended: ExtendedOffsets,
}

/// The offsets past the standard ones.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum ExtendedOffsets {
    /// None.
    NoMore,
    /// A word and a number: `G54.1 P1`, `G154 P1`, `G59 P7`.
    Numbered {
        /// The word (`G54.1`).
        code: String,
        /// The letter of the number (`P`).
        letter: String,
        /// The number of the first offset past the standard ones: 1 on most, 7 where the number names the offset itself
        /// (`G59 P7` is the seventh); 1 when the file does not say.
        #[serde(default = "first_numbered")]
        first: u16,
        /// How many there are.
        count: u16,
    },
    /// A word of its own to each, a letter and a number with no space: `G505` ... `G599`.
    Coded {
        /// The letter (`G`).
        letter: String,
        /// The number of the first (`505`).
        first: u16,
        /// How many there are.
        count: u16,
    },
}

/// The number of the first numbered offset a file does not name: 1, as `G54.1 P1` and `G154 P1` count.
const fn first_numbered() -> u16 {
    1
}

/// The numbers of the offsets past the standard ones: the first and how many.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OffsetRun {
    /// The number of the first.
    first: u16,
    /// How many there are.
    count: u16,
}

impl OffsetRun {
    /// The number of the offset `past` places past the standard ones (from 1); `None` past the last.
    fn number(self, past: u16) -> Option<u16> {
        let within = past >= 1 && past <= self.count;
        within.then(|| self.first.checked_add(past - 1)).flatten()
    }

    /// How many there are.
    pub(crate) fn count(self) -> u16 {
        self.count
    }

    /// The number of the last; `None` for a run of none, or one past the numbers a word holds.
    pub(crate) fn last(self) -> Option<u16> {
        self.count.checked_sub(1).and_then(|more| self.first.checked_add(more))
    }
}

impl ExtendedOffsets {
    /// The numbers of the offsets past the standard ones; `None` for none.
    pub(crate) fn run(&self) -> Option<OffsetRun> {
        match self {
            ExtendedOffsets::NoMore => None,
            ExtendedOffsets::Numbered { first, count, .. } | ExtendedOffsets::Coded { first, count, .. } => {
                Some(OffsetRun { first: *first, count: *count })
            }
        }
    }

    /// THE WORDS OF THE OFFSET `past` places past the standard ones (from 1); `None` past the last.
    pub(crate) fn word(&self, past: u16) -> Option<String> {
        let number = self.run()?.number(past)?;
        match self {
            ExtendedOffsets::NoMore => None,
            ExtendedOffsets::Numbered { code, letter, .. } => Some(format!("{code} {letter}{number}")),
            ExtendedOffsets::Coded { letter, .. } => Some(format!("{letter}{number}")),
        }
    }
}

/// The block templates, as the file writes them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BlocksFile {
    /// After the opening mark and the program number: the header.
    pub(crate) start: Vec<LineFile>,
    /// After the header: the words that put the controller into a known state.
    pub(crate) safe_start: Vec<LineFile>,
    /// At every tool change of the program.
    pub(crate) tool_change: Vec<LineFile>,
    /// After the last move, before the closing mark: stop, return, end of program.
    pub(crate) end: Vec<LineFile>,
}

/// One line of a block template, as the file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum LineFile {
    /// Words: `Code("T{tool.number} M6")`.
    Code(String),
    /// A comment line, written in the controller's comment style: `Comment("{program.name}")`.
    Comment(String),
    /// Words followed by a comment on the same line.
    CodeComment {
        /// The words.
        code: String,
        /// The comment.
        comment: String,
    },
}

/// Which list of block templates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockName {
    /// The header.
    Start,
    /// The known state.
    SafeStart,
    /// The tool change.
    ToolChange,
    /// The end.
    End,
}
