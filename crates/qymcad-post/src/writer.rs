//! The lines of one file as a controller wants them: words joined by its spacing, blocks numbered by its line
//! numbers, comments in its style, every line held to its length and ended by its line end.
//!
//! One job: the frame of a line. The engine decides which words a block holds; this writer alone decides how the
//! block is spelled, so no part of the engine pastes a space, an `N` or a parenthesis of its own.

use crate::Controller;
use crate::PostRefusal;
use crate::schema::{LineEnd, LineNumbersFile, PastMax, Spacing};

/// The number the next block takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NextNumber {
    /// The controller numbers no blocks.
    Off,
    /// This number.
    At(u32),
    /// The numbers ran past `u32`; the next block goes past the highest number.
    Overflowed,
}

/// Whether a line takes a line number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Numbering {
    /// A block: numbered when the controller numbers blocks.
    Numbered,
    /// The program number line: never numbered.
    Unnumbered,
}

/// The text of one file being written.
#[derive(Debug)]
pub(crate) struct Writer<'c> {
    controller: &'c Controller,
    text: String,
    lines: usize,
    next: NextNumber,
}

impl<'c> Writer<'c> {
    /// An empty file for `controller`.
    pub(crate) fn new(controller: &'c Controller) -> Writer<'c> {
        let next = match &controller.program.line_numbers {
            LineNumbersFile::Off => NextNumber::Off,
            LineNumbersFile::On { start, .. } => NextNumber::At(*start),
        };
        Writer { controller, text: String::new(), lines: 0, next }
    }

    /// The separator between words.
    fn space(&self) -> &'static str {
        match self.controller.program.spacing {
            Spacing::Spaced => " ",
            Spacing::Packed => "",
        }
    }

    /// A line that is never numbered: a tape mark, the program number.
    pub(crate) fn plain(&mut self, line: &str) -> Result<(), PostRefusal> {
        self.push(line)
    }

    /// A block of `words`, numbered when the controller numbers blocks. An empty block writes nothing.
    pub(crate) fn block(&mut self, words: &[String]) -> Result<(), PostRefusal> {
        if words.is_empty() {
            return Ok(());
        }
        let joined = words.join(self.space());
        self.numbered(&joined)
    }

    /// Words written by a template (or the program number), with a comment after them when given and when the
    /// controller writes comments. Runs of spaces in the words collapse to one; words that fill to nothing and no
    /// comment write no line.
    pub(crate) fn code(&mut self, code: &str, comment: Option<&str>, numbering: Numbering) -> Result<(), PostRefusal> {
        let words: Vec<&str> = code.split_whitespace().collect();
        let joined = words.join(" ");
        let controller = self.controller;
        let said = comment.and_then(|text| controller.comment(text));
        let line = match said {
            None => joined,
            Some(note) if joined.is_empty() => note,
            Some(note) => format!("{joined}{}{note}", self.space()),
        };
        if line.is_empty() {
            return Ok(());
        }
        match numbering {
            Numbering::Numbered => self.numbered(&line),
            Numbering::Unnumbered => self.push(&line),
        }
    }

    /// A comment on lines of its own, as many as the line length of the controller takes; nothing where the controller
    /// writes no comments.
    pub(crate) fn comment(&mut self, text: &str) -> Result<(), PostRefusal> {
        let controller = self.controller;
        let room = controller.program.max_line.map_or(usize::MAX, |max| usize::try_from(max).unwrap_or(usize::MAX));
        let lines = controller.comment_lines(text, room.saturating_sub(self.number_length()));
        lines.iter().try_for_each(|line| self.numbered(line))
    }

    /// The most characters a line number takes before the words of its block, the space after it counted: the width of the
    /// highest number, so a comment is broken alike wherever it stands in the program.
    fn number_length(&self) -> usize {
        match &self.controller.program.line_numbers {
            LineNumbersFile::Off => 0,
            LineNumbersFile::On { letter, max, width, .. } => {
                let digits = max.to_string().len().max(usize::from(*width));
                letter.chars().count() + digits + self.space().len()
            }
        }
    }

    /// `body` behind the next line number, when the controller numbers blocks.
    fn numbered(&mut self, body: &str) -> Result<(), PostRefusal> {
        let controller = self.controller;
        let LineNumbersFile::On { letter, start, step, max, width, past_max } = &controller.program.line_numbers else {
            return self.push(body);
        };
        let current = match self.next {
            NextNumber::At(number) if number <= *max => number,
            NextNumber::At(_) | NextNumber::Overflowed => match past_max {
                PastMax::Wrap => *start,
                PastMax::Refuse => return Err(PostRefusal::LineNumbersExhausted { max: *max }),
            },
            NextNumber::Off => *start,
        };
        self.next = current.checked_add(*step).map_or(NextNumber::Overflowed, NextNumber::At);
        let line = format!("{letter}{current:0width$}{}{body}", self.space(), width = usize::from(*width));
        self.push(&line)
    }

    /// `line` held to the controller's length and ended by its line end.
    fn push(&mut self, line: &str) -> Result<(), PostRefusal> {
        let controller = self.controller;
        let length = line.chars().count();
        if let Some(max) = controller.program.max_line
            && length > usize::try_from(max).unwrap_or(usize::MAX)
        {
            return Err(PostRefusal::LineTooLong { line: self.lines, length, max });
        }
        self.text.push_str(line);
        self.text.push_str(match controller.program.line_end {
            LineEnd::Lf => "\n",
            LineEnd::CrLf => "\r\n",
        });
        self.lines = self.lines.saturating_add(1);
        Ok(())
    }

    /// The text written.
    pub(crate) fn finish(self) -> String {
        self.text
    }
}
