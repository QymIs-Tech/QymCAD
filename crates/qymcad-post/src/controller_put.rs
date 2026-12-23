//! THE EVERYDAY FIELDS OF A CONTROLLER AS A CARD SHOWS THEM ([`ControllerShown`]), and one of them written again in the
//! text of its file ([`ControllerPut`], [`Controller::rewritten`]): its value in the place of the one the text holds,
//! every other letter - the comments too - as it stands, the text read again by the one reader, so a card never writes
//! a file that does not read. The one job owned here: which fields a card has, and their values as the file writes
//! them; the words, the templates and the cycles of a controller are changed in its text.

use qymcad_home::{Put, quoted, with_values};

use crate::machine_put::one_line;
use crate::schema::{ArcCentre, CommentStyle, FirstMove, LineEnd, LineNumbersFile, PastMax, Spacing};
use crate::{Controller, ControllerProblem, DecimalPoint};

/// Whether blocks are numbered, as a card shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinesNumbered {
    /// Not numbered.
    Off,
    /// Numbered from the first number by a step.
    On {
        /// The first number.
        first: u32,
        /// The step between numbers.
        step: u32,
    },
}

/// The fields of a controller a card shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControllerShown {
    /// The name shown in lists.
    pub name: String,
    /// The extension of a written file, without the dot.
    pub extension: String,
    /// The end of a line.
    pub line_end: LineEnd,
    /// Whether blocks are numbered.
    pub lines: LinesNumbered,
    /// The longest line the controller reads, characters; `None` for no limit.
    pub max_line: Option<u32>,
    /// What parts the words of a block.
    pub spacing: Spacing,
    /// The decimals of a coordinate.
    pub decimals: u8,
    /// Whether a whole coordinate carries its point.
    pub point: DecimalPoint,
    /// The decimals of a feed.
    pub feed_decimals: u8,
    /// How the centre of an arc is given.
    pub centre: ArcCentre,
    /// How the first rapid after a tool change is written.
    pub first_move: FirstMove,
    /// The word of the flood coolant; `None` where there is none.
    pub flood: Option<String>,
    /// The word of the mist; `None` where there is none.
    pub mist: Option<String>,
    /// The marks around a comment.
    pub comments: CommentStyle,
}

impl ControllerShown {
    /// The fields of `controller`.
    #[must_use]
    pub fn of(controller: &Controller) -> ControllerShown {
        let axis = controller.numbers.axis.spec();
        ControllerShown {
            name: controller.name.clone(),
            extension: controller.extension.clone(),
            line_end: controller.program.line_end,
            lines: match &controller.program.line_numbers {
                LineNumbersFile::Off => LinesNumbered::Off,
                LineNumbersFile::On { start, step, .. } => LinesNumbered::On { first: *start, step: *step },
            },
            max_line: controller.program.max_line,
            spacing: controller.program.spacing,
            decimals: axis.decimals,
            point: axis.point,
            feed_decimals: controller.numbers.feed.spec().decimals,
            centre: controller.arcs.centre,
            first_move: controller.tool_change.first_move,
            flood: controller.coolant.flood.clone(),
            mist: controller.coolant.mist.clone(),
            comments: controller.comments.style,
        }
    }
}

/// ONE FIELD OF A CONTROLLER AS A CARD PUTS IT.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControllerPut {
    /// The name shown in lists.
    Name(String),
    /// The extension of a written file, without the dot.
    Extension(String),
    /// The end of a line.
    LineEnd(LineEnd),
    /// No block numbered.
    Unnumbered,
    /// Every block numbered: `N10`, `N20`, ... to 99999 and again from the first.
    Numbered,
    /// The first number of the blocks, of a controller that numbers them.
    FirstNumber(u32),
    /// The step between the numbers, of a controller that numbers them.
    NumberStep(u32),
    /// The longest line; `None` for no limit.
    MaxLine(Option<u32>),
    /// What parts the words of a block.
    Spacing(Spacing),
    /// The decimals of a coordinate.
    Decimals(u8),
    /// Whether a whole coordinate carries its point.
    Point(DecimalPoint),
    /// The decimals of a feed.
    FeedDecimals(u8),
    /// How the centre of an arc is given.
    Centre(ArcCentre),
    /// How the first rapid after a tool change is written.
    FirstMove(FirstMove),
    /// The word of the flood coolant; `None` for none.
    Flood(Option<String>),
    /// The word of the mist; `None` for none.
    Mist(Option<String>),
    /// The marks around a comment.
    Comments(CommentStyle),
}

impl ControllerPut {
    /// The path of its field in the file.
    fn field(&self) -> &'static str {
        match self {
            ControllerPut::Name(_) => "name",
            ControllerPut::Extension(_) => "extension",
            ControllerPut::LineEnd(_) => "program.line_end",
            ControllerPut::Unnumbered | ControllerPut::Numbered => "program.line_numbers",
            ControllerPut::FirstNumber(_) => "program.line_numbers.start",
            ControllerPut::NumberStep(_) => "program.line_numbers.step",
            ControllerPut::MaxLine(_) => "program.max_line",
            ControllerPut::Spacing(_) => "program.spacing",
            ControllerPut::Decimals(_) => "numbers.axis.decimals",
            ControllerPut::Point(_) => "numbers.axis.point",
            ControllerPut::FeedDecimals(_) => "numbers.feed.decimals",
            ControllerPut::Centre(_) => "arcs.centre",
            ControllerPut::FirstMove(_) => "tool_change.first_move",
            ControllerPut::Flood(_) => "coolant.flood",
            ControllerPut::Mist(_) => "coolant.mist",
            ControllerPut::Comments(_) => "comments.style",
        }
    }

    /// Its value as the file writes it.
    fn value(&self) -> String {
        match self {
            ControllerPut::Name(text) | ControllerPut::Extension(text) => quoted(text),
            ControllerPut::LineEnd(end) => one_line(end),
            ControllerPut::Unnumbered => one_line(&LineNumbersFile::Off),
            ControllerPut::Numbered => one_line(&LineNumbersFile::On {
                letter: "N".to_owned(),
                start: 10,
                step: 10,
                max: 99_999,
                width: 0,
                past_max: PastMax::Wrap,
            }),
            ControllerPut::FirstNumber(number) | ControllerPut::NumberStep(number) => one_line(number),
            ControllerPut::MaxLine(most) => one_line(most),
            ControllerPut::Spacing(spacing) => one_line(spacing),
            ControllerPut::Decimals(decimals) | ControllerPut::FeedDecimals(decimals) => one_line(decimals),
            ControllerPut::Point(point) => one_line(point),
            ControllerPut::Centre(centre) => one_line(centre),
            ControllerPut::FirstMove(first) => one_line(first),
            ControllerPut::Flood(word) | ControllerPut::Mist(word) => one_line(word),
            ControllerPut::Comments(style) => one_line(style),
        }
    }
}

impl Controller {
    /// THE FILE `text` OF A CONTROLLER WITH THE FIELD `put` WRITTEN AGAIN: its value in the place of the one the text
    /// holds, every other letter as it stands.
    ///
    /// # Errors
    ///
    /// The [`ControllerProblem`] of the text written, when it does not read: a value the controller refuses; of a text
    /// that has no such field.
    pub fn rewritten(text: &str, put: &ControllerPut) -> Result<String, ControllerProblem> {
        let puts = [Put { field: put.field(), value: put.value() }];
        let written =
            with_values(text, &puts).map_err(|wrong| ControllerProblem::NotRon { line: 1, column: 1, wrong })?;
        Controller::parse(written.as_bytes()).map(|_| written)
    }
}
