//! A controller description read and checked: the one reader of a controller file, the resource kind it is, and the
//! built-in controllers baked into the program.
//!
//! One job: bytes -> [`Controller`] or a [`ControllerProblem`]. The same reader runs for a built-in file, for a
//! person's file, before a save and in the checks, so a built-in that does not read is refused the way a person's is.
//! Everything the engine trusts later (a number format, a template, an angle, a replacement character) is checked
//! here, once.

use include_dir::{Dir, include_dir};
use qymcad_home::{
    BuiltIn, Limits, Put, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind, quoted, ron_file, with_values,
};
use qymcad_phrase::Said;
use qymcad_toolpath::WorkOffset;

use crate::CycleName;
use crate::copy::CopyAs;
use crate::number::{NumberFormat, NumberSpec};
use crate::problem::{ControllerProblem, NumberRole};
use crate::schema::{
    ArcCentre, ArcFallbackFile, ArcPlane, BackToWords, BlockName, Charset, CommentCase, CommentStyle, CommentsFile,
    CompensationFile, ControllerFile, CoolantWords, CycleFallback, CycleForm, CyclesFile, Distance, DwellWord,
    FileNameFile, LineFile, LineNumbersFile, Modal, MotionWords, OffsetRun, Offsets, ProgramNumber, ProgramShape,
    Repeat, SpindleWords, ToolChangeRule, UnitWords,
};
use crate::template::{CycleCall, Template};

/// The largest controller file read. The built-in ones weigh 3 to 5 KiB; sixty-four leaves room for a long hand-made
/// header and refuses a stray archive unread.
const MAX_CONTROLLER_BYTES: u64 = 64 * 1024;

/// The longest program number padding taken: ten digits hold every `u32`.
const MAX_NUMBER_DIGITS: u8 = 10;

/// The fewest characters a name of a program may be held to past its first letters: the place of the operation in its
/// program and the mark after it (`01_`), and five of the name of the operation.
const LEAST_NAME_ROOM: usize = 8;

/// The built-in controllers, embedded at build time from `controllers` beside this crate's manifest. Read only.
static BUILT_IN: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/controllers");

/// The built-in controllers as the resource engine takes them.
#[must_use]
pub fn built_in_controllers() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN, ResourceKind::Controller)
}

/// The number formats, checked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Formats {
    /// Coordinates, arc centres and radii, cycle levels, tool diameters.
    pub(crate) axis: NumberFormat,
    /// Feeds.
    pub(crate) feed: NumberFormat,
    /// Spindle speeds.
    pub(crate) spindle: NumberFormat,
    /// Dwell times.
    pub(crate) dwell: NumberFormat,
}

/// How arcs are written, checked.
#[derive(Clone, Debug)]
pub(crate) struct Arcs {
    /// How the centre is given.
    pub(crate) centre: ArcCentre,
    /// The planes arcs turn in.
    pub(crate) planes: Vec<ArcPlane>,
    /// The widest arc one block turns, in radians, above 0 and at most a whole turn.
    pub(crate) max_sweep: f64,
    /// What happens to an arc the controller cannot write; a `Lines` sag is above zero.
    pub(crate) fallback: ArcFallbackFile,
}

/// How the controller runs one drilling cycle itself, checked.
#[derive(Clone, Debug)]
pub(crate) enum OwnWord {
    /// By a word (`G83`), the values in letters after it.
    Code(String),
    /// By a call with the values inside it.
    Call(CycleCall),
}

/// A drilling cycle the controller runs itself, checked.
#[derive(Clone, Debug)]
pub(crate) struct OwnCycle {
    /// Which cycle.
    pub(crate) kind: CycleName,
    /// How it is written.
    pub(crate) word: OwnWord,
    /// The word written with the speed in a block of its own before it; none on most.
    pub(crate) spindle_word: Option<String>,
}

/// The drilling cycles of the controller, checked.
#[derive(Clone, Debug)]
pub(crate) struct Cycles {
    /// The cycles it runs.
    pub(crate) native: Vec<OwnCycle>,
    /// What happens to a cycle not on the list.
    pub(crate) otherwise: CycleFallback,
    /// The words of the level the tool returns to between holes.
    pub(crate) back_to: BackToWords,
    /// The word that ends a cycle.
    pub(crate) cancel: String,
    /// Whether every hole after the first repeats the whole of its words.
    pub(crate) points: Repeat,
}

/// One line of a block template, parsed.
#[derive(Clone, Debug)]
pub(crate) enum TemplateLine {
    /// Words.
    Code(Template),
    /// A comment line.
    Comment(Template),
    /// Words and a comment on one line.
    CodeComment {
        /// The words.
        code: Template,
        /// The comment.
        comment: Template,
    },
}

/// The block templates, parsed.
#[derive(Clone, Debug)]
pub(crate) struct Blocks {
    /// The header.
    pub(crate) start: Vec<TemplateLine>,
    /// The known state.
    pub(crate) safe_start: Vec<TemplateLine>,
    /// The tool change.
    pub(crate) tool_change: Vec<TemplateLine>,
    /// The end.
    pub(crate) end: Vec<TemplateLine>,
}

impl Blocks {
    /// The list named `name`.
    pub(crate) fn list(&self, name: BlockName) -> &[TemplateLine] {
        match name {
            BlockName::Start => &self.start,
            BlockName::SafeStart => &self.safe_start,
            BlockName::ToolChange => &self.tool_change,
            BlockName::End => &self.end,
        }
    }
}

/// A controller description, every part of it checked. Made only by [`Controller::parse`] (or [`Resource::read`],
/// which calls it).
#[derive(Clone, Debug)]
pub struct Controller {
    pub(crate) id: ResourceId,
    pub(crate) name: String,
    pub(crate) extension: String,
    pub(crate) program: ProgramShape,
    pub(crate) numbers: Formats,
    pub(crate) units: UnitWords,
    pub(crate) distance: Distance,
    pub(crate) motion: MotionWords,
    pub(crate) modal: Modal,
    pub(crate) arcs: Arcs,
    pub(crate) cycles: Cycles,
    pub(crate) tool_change: ToolChangeRule,
    pub(crate) spindle: SpindleWords,
    pub(crate) coolant: CoolantWords,
    pub(crate) dwell: DwellWord,
    pub(crate) comments: CommentsFile,
    pub(crate) offsets: Offsets,
    pub(crate) blocks: Blocks,
    pub(crate) compensation: CompensationFile,
}

/// Whether a controller offsets the path by the radius of the tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompensationRead {
    /// It does: a contour may leave the radius or the wear to it.
    Reads,
    /// It does not: a contour is written as the path of the centre.
    NotRead,
}

impl Controller {
    /// The controller described by the RON text in `bytes`.
    ///
    /// # Errors
    ///
    /// The [`ControllerProblem`] of the first part that does not read or does not hold.
    pub fn parse(bytes: &[u8]) -> Result<Controller, ControllerProblem> {
        qymcad_math::work::did(qymcad_math::work::WorkKind::KitRead, 1);
        let file: ControllerFile = ron_file(bytes, MAX_CONTROLLER_BYTES)?;
        let id = ResourceId::new(&file.id).ok_or(ControllerProblem::BadId)?;
        let extension_fits =
            !file.extension.is_empty() && file.extension.chars().all(|character| character.is_ascii_alphanumeric());
        if !extension_fits {
            return Err(ControllerProblem::BadExtension);
        }
        check_frame(&file.program)?;
        check_comments(&file.comments)?;
        check_offsets(&file.offsets)?;
        Ok(Controller {
            id,
            name: file.name,
            extension: file.extension,
            program: file.program,
            numbers: Formats {
                axis: format_of(file.numbers.axis, NumberRole::Axis)?,
                feed: format_of(file.numbers.feed, NumberRole::Feed)?,
                spindle: format_of(file.numbers.spindle, NumberRole::Spindle)?,
                dwell: format_of(file.numbers.dwell, NumberRole::Dwell)?,
            },
            units: file.units,
            distance: file.distance,
            motion: file.motion,
            modal: file.modal,
            arcs: arcs_of(file.arcs)?,
            cycles: cycles_of(file.cycles)?,
            tool_change: file.tool_change,
            spindle: file.spindle,
            coolant: file.coolant,
            dwell: file.dwell,
            comments: file.comments,
            offsets: file.offsets,
            compensation: file.compensation,
            blocks: Blocks {
                start: lines_of(&file.blocks.start, BlockName::Start)?,
                safe_start: lines_of(&file.blocks.safe_start, BlockName::SafeStart)?,
                tool_change: lines_of(&file.blocks.tool_change, BlockName::ToolChange)?,
                end: lines_of(&file.blocks.end, BlockName::End)?,
            },
        })
    }

    /// THE FILE `text` OF A CONTROLLER WRITTEN AGAIN as the copy `to`: its id and its name changed, every other letter
    /// of it - the comments too - as it stands.
    ///
    /// # Errors
    ///
    /// The [`ControllerProblem`] of the copy, when it does not read, or of a text that holds no id or name.
    pub fn copied(text: &str, to: CopyAs<'_>) -> Result<String, ControllerProblem> {
        let puts = [Put { field: "id", value: quoted(to.id.as_str()) }, Put { field: "name", value: quoted(to.name) }];
        let copy = with_values(text, &puts).map_err(|wrong| ControllerProblem::NotRon { line: 1, column: 1, wrong })?;
        Controller::parse(copy.as_bytes()).map(|_| copy)
    }

    /// Whether the controller offsets the path by the radius of the tool (`G41`/`G42`).
    #[must_use]
    pub fn compensates(&self) -> CompensationRead {
        match self.compensation {
            CompensationFile::NotRead => CompensationRead::NotRead,
            CompensationFile::Words { .. } => CompensationRead::Reads,
        }
    }

    /// THE WORD OF THE PROGRAM NUMBER `number` as the head of a file of this controller carries it (`O1001`, `O01001`);
    /// `None` for a controller that writes no number: its file is known by its name alone.
    #[must_use]
    pub fn number_word(&self, number: u32) -> Option<String> {
        match &self.program.number {
            ProgramNumber::NotWritten => None,
            ProgramNumber::Word { letter, digits, .. } => {
                Some(format!("{letter}{number:0width$}", width = usize::from(*digits)))
            }
        }
    }

    /// THE NAME OF A FILE CALLED `title` as the controller takes it, without the extension: as it stands where any name
    /// is taken; else in Latin letters, digits and `_` - a Cyrillic letter by its sound, any other character as `_` -
    /// after the first letters the controller asks, cut to the longest name it reads.
    #[must_use]
    pub fn file_name(&self, title: &str) -> String {
        match &self.program.file_name {
            FileNameFile::Any => title.to_owned(),
            FileNameFile::Identifier { begin, max } => {
                let latin = title.chars().map(|one| crate::latin::in_latin(one).unwrap_or_else(|| String::from(one)));
                let written = latin.collect::<String>();
                let read = written.chars().map(|one| if one.is_ascii_alphanumeric() { one } else { '_' });
                begin.chars().chain(read).take(usize::from(*max)).collect()
            }
        }
    }

    /// The stable id a machine names the controller by.
    #[must_use]
    pub fn id(&self) -> &ResourceId {
        &self.id
    }

    /// The name shown in lists.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The extension of a written file, without the dot.
    #[must_use]
    pub fn extension(&self) -> &str {
        &self.extension
    }

    /// EVERY WORK OFFSET OF THE CONTROLLER with its word, the first first: its standard ones (`G54` ... `G59`) and
    /// those
    /// past them (`G54.1 P1` ... on a Fanuc, `G505` ... on a Sinumerik) - what a tool lists for a setup to choose.
    /// [`Controller::offset_word`] names each of them and none past the last.
    #[must_use]
    pub fn offsets(&self) -> Vec<OffsetWord> {
        let standard = u16::try_from(self.offsets.standard.len()).unwrap_or(u16::MAX);
        let extended = self.offsets.extended.run().map_or(0, OffsetRun::count);
        (1..=standard.saturating_add(extended))
            .filter_map(WorkOffset::new)
            .filter_map(|offset| Some(OffsetWord { word: self.offset_word(offset)?, offset }))
            .collect()
    }

    /// THE WORD OF THE WORK OFFSET `offset` as a program of this controller calls it (`G54`, `G54.1 P1`, `G505`);
    /// `None` past the last it has.
    #[must_use]
    pub fn offset_word(&self, offset: WorkOffset) -> Option<String> {
        let index = offset.index();
        let standard = &self.offsets.standard;
        if let Some(word) = standard.get(usize::from(index).saturating_sub(1)) {
            return Some(word.clone());
        }
        self.offsets.extended.word(index.saturating_sub(u16::try_from(standard.len()).unwrap_or(u16::MAX)))
    }

    /// The comment `text` as the controller writes it on one line, marks included; none where the controller writes no
    /// comments.
    pub(crate) fn comment(&self, text: &str) -> Option<String> {
        self.marked(&self.readable(text))
    }

    /// THE LINES OF THE COMMENT `text`, each of at most `room` characters with its marks: one line within the room,
    /// else broken between words, a word longer than a line broken anywhere; none where the controller writes no comments.
    pub(crate) fn comment_lines(&self, text: &str, room: usize) -> Vec<String> {
        let marks = self.marked("").map_or(0, |marks| marks.chars().count());
        let pieces = pieces(&self.readable(text), room.saturating_sub(marks).max(1));
        pieces.iter().filter_map(|piece| self.marked(piece)).collect()
    }

    /// `text` in the characters and the case the controller reads in a comment: where it reads ASCII alone a Cyrillic
    /// letter is written in Latin letters ([`crate::latin::in_latin`]); any other character it refuses becomes the
    /// replacement.
    fn readable(&self, text: &str) -> String {
        let rule = &self.comments;
        let latin: String = match rule.charset {
            Charset::Any => text.to_owned(),
            Charset::Ascii => {
                let written = |one: char| crate::latin::in_latin(one).unwrap_or_else(|| String::from(one));
                text.chars().map(written).collect()
            }
        };
        let read = latin.chars().map(|one| if rule.reads(one) { one } else { rule.replacement }).collect::<String>();
        match rule.case {
            CommentCase::AsWritten => read,
            CommentCase::Upper => read.to_uppercase(),
        }
    }

    /// `text` between the marks of a comment; none where the controller writes no comments.
    fn marked(&self, text: &str) -> Option<String> {
        match self.comments.style {
            CommentStyle::Parens => Some(format!("({text})")),
            CommentStyle::Semicolon => Some(format!("; {text}")),
            CommentStyle::Omitted => None,
        }
    }
}

/// `text` in pieces of at most `most` characters (at least 1): whole where it fits, else broken between words.
fn pieces(text: &str, most: usize) -> Vec<String> {
    if text.chars().count() <= most {
        return vec![text.to_owned()];
    }
    let mut pieces: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        let held = line.chars().count();
        if held > 0 && held + 1 + word.len() <= most {
            line.push(' ');
        } else if held > 0 {
            pieces.push(std::mem::take(&mut line));
        }
        while word.len() > most {
            let rest = word.split_off(most);
            pieces.push(word.into_iter().collect());
            word = rest;
        }
        line.extend(word);
    }
    if !line.is_empty() {
        pieces.push(line);
    }
    pieces
}

/// The checked number format of `spec`.
fn format_of(spec: NumberSpec, role: NumberRole) -> Result<NumberFormat, ControllerProblem> {
    NumberFormat::new(spec).ok_or(ControllerProblem::BadNumberFormat { role })
}

/// The program number, the line numbers and the names of the files hold.
fn check_frame(program: &ProgramShape) -> Result<(), ControllerProblem> {
    if let ProgramNumber::Word { digits, max, .. } = &program.number
        && (*digits > MAX_NUMBER_DIGITS || *max == 0)
    {
        return Err(ControllerProblem::BadProgramNumber);
    }
    if let LineNumbersFile::On { start, step, max, .. } = &program.line_numbers
        && (*step == 0 || start > max)
    {
        return Err(ControllerProblem::BadLineNumbers);
    }
    if let FileNameFile::Identifier { begin, max } = &program.file_name {
        let letters = begin.len() >= 2 && begin.chars().all(|one| one.is_ascii_alphabetic());
        if !letters || usize::from(*max) < begin.len() + LEAST_NAME_ROOM {
            return Err(ControllerProblem::BadFileName);
        }
    }
    Ok(())
}

/// The replacement of a refused comment character is printable ASCII and not itself refused.
fn check_comments(comments: &CommentsFile) -> Result<(), ControllerProblem> {
    let replacement = comments.replacement;
    let printable = replacement.is_ascii() && !replacement.is_ascii_control();
    if printable && !comments.forbidden.contains(replacement) { Ok(()) } else { Err(ControllerProblem::BadReplacement) }
}

/// The offsets past the standard ones, if any, are some and numbered within what a word holds.
fn check_offsets(offsets: &Offsets) -> Result<(), ControllerProblem> {
    match offsets.extended.run() {
        None => Ok(()),
        Some(run) => run.last().map(|_| ()).ok_or(ControllerProblem::BadOffsets),
    }
}

/// The arcs of the file, the sweep in radians and the sag checked.
fn arcs_of(file: crate::schema::ArcsFile) -> Result<Arcs, ControllerProblem> {
    let sweep_fits = file.max_sweep_deg.is_finite() && file.max_sweep_deg > 0.0 && file.max_sweep_deg <= 360.0;
    if !sweep_fits {
        return Err(ControllerProblem::SweepOutOfRange);
    }
    if let ArcFallbackFile::Lines { sag_mm } = file.fallback
        && !(sag_mm.is_finite() && sag_mm > 0.0)
    {
        return Err(ControllerProblem::SagNotPositive);
    }
    Ok(Arcs {
        centre: file.centre,
        planes: file.planes,
        max_sweep: file.max_sweep_deg.to_radians(),
        fallback: file.fallback,
    })
}

/// The drilling cycles of the file, the calls parsed.
fn cycles_of(file: CyclesFile) -> Result<Cycles, ControllerProblem> {
    let form = file.written;
    let native = file.native.into_iter().map(|one| {
        let kind = one.kind;
        let word = match form {
            CycleForm::Words => OwnWord::Code(one.code),
            CycleForm::Calls => OwnWord::Call(
                CycleCall::parse(&one.code, kind)
                    .map_err(|fault| ControllerProblem::BadCycleCall { cycle: kind, fault })?,
            ),
        };
        Ok(OwnCycle { kind, word, spindle_word: one.spindle_word })
    });
    Ok(Cycles {
        native: native.collect::<Result<_, ControllerProblem>>()?,
        otherwise: file.otherwise,
        back_to: file.back_to,
        cancel: file.cancel,
        points: file.points,
    })
}

/// The parsed lines of one block list.
fn lines_of(lines: &[LineFile], block: BlockName) -> Result<Vec<TemplateLine>, ControllerProblem> {
    lines
        .iter()
        .enumerate()
        .map(|(line, written)| {
            let parse = |text: &str| {
                Template::parse(text).map_err(|fault| ControllerProblem::BadTemplate { block, line, fault })
            };
            Ok(match written {
                LineFile::Code(code) => TemplateLine::Code(parse(code)?),
                LineFile::Comment(comment) => TemplateLine::Comment(parse(comment)?),
                LineFile::CodeComment { code, comment } => {
                    TemplateLine::CodeComment { code: parse(code)?, comment: parse(comment)? }
                }
            })
        })
        .collect()
}

impl Resource for Controller {
    const KIND: ResourceKind = ResourceKind::Controller;
    const LIMITS: Limits = Limits { max_bytes: MAX_CONTROLLER_BYTES, max_entries: 1 };

    fn read(bytes: ResourceBytes) -> Result<Controller, Refusal> {
        match bytes {
            ResourceBytes::File(data) => Controller::parse(&data).map_err(|problem| Refusal::new(problem.phrase())),
            ResourceBytes::Folder(_) => Err(Refusal::new(ControllerProblem::NotAFile.phrase())),
        }
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}

/// A work offset and the word a program of its controller calls it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OffsetWord {
    /// The offset.
    pub offset: WorkOffset,
    /// Its word: `G54`, `G54.1 P1`, `G505`.
    pub word: String,
}
