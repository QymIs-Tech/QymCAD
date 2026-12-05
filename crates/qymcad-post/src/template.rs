//! A block template of a controller: text with closed placeholders (`T{tool.number} M6`), parsed once when the
//! controller file is read and filled by the engine.
//!
//! One job: the grammar of a template. A placeholder is a name between `{` and `}`, taken from the closed list
//! [`Placeholder::ALL`]; a name not on it, a `{` never closed and a `}` never opened are refused when the file is
//! read, so a template that reads never writes an empty hole or a brace into a program. There is no condition, loop or
//! expression: what a template cannot say is a plugin's job, never the template's.

use crate::PostRefusal;

/// A value a template may name. The list is closed: a name not in it is refused when the file is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Placeholder {
    /// `{program.name}`: the name of the operation the file is written for.
    ProgramName,
    /// `{program.number}`: the program number, padded as the controller's O-word is.
    ProgramNumber,
    /// `{units}`: the word of the program's units (`G21` / `G20`), empty where the controller writes none.
    Units,
    /// `{distance}`: the word of the distance mode the controller is written in (`G90` / `G91`).
    Distance,
    /// `{plane}`: the word of the XY plane (`G17`), the plane every program starts in.
    Plane,
    /// `{offset}`: the word of the work offset of the setup (`G54`, `G54.1 P7`).
    Offset,
    /// `{tool.number}`: the number of the tool in hand (in the start block, the first tool; in the end, the last).
    ToolNumber,
    /// `{tool.name}`: the name of that tool.
    ToolName,
    /// `{tool.diameter}`: the cutting diameter of that tool, in the units of the program and the axis format.
    ToolDiameter,
    /// `{spindle.rpm}`: the first spindle speed the program asks after this point, in the spindle format.
    SpindleRpm,
}

impl Placeholder {
    /// Every placeholder.
    pub const ALL: [Placeholder; 10] = [
        Placeholder::ProgramName,
        Placeholder::ProgramNumber,
        Placeholder::Units,
        Placeholder::Distance,
        Placeholder::Plane,
        Placeholder::Offset,
        Placeholder::ToolNumber,
        Placeholder::ToolName,
        Placeholder::ToolDiameter,
        Placeholder::SpindleRpm,
    ];

    /// The name written between the braces.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Placeholder::ProgramName => "program.name",
            Placeholder::ProgramNumber => "program.number",
            Placeholder::Units => "units",
            Placeholder::Distance => "distance",
            Placeholder::Plane => "plane",
            Placeholder::Offset => "offset",
            Placeholder::ToolNumber => "tool.number",
            Placeholder::ToolName => "tool.name",
            Placeholder::ToolDiameter => "tool.diameter",
            Placeholder::SpindleRpm => "spindle.rpm",
        }
    }

    /// The placeholder written as `name`; none for a name not on the list.
    fn named(name: &str) -> Option<Placeholder> {
        Placeholder::ALL.into_iter().find(|placeholder| placeholder.name() == name)
    }
}

/// Why the text of a template was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateFault {
    /// A `{` with no `}` after it.
    Unclosed {
        /// The place of the `{` among the characters of the text, from 0.
        at: usize,
    },
    /// A `}` with no `{` before it.
    StrayBrace {
        /// The place of the `}` among the characters of the text, from 0.
        at: usize,
    },
    /// A name between braces that is not on the list of placeholders.
    Unknown {
        /// The name as written.
        name: String,
    },
}

/// One piece of a template.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    /// Text written as it stands.
    Text(String),
    /// A value filled in by the engine.
    Slot(Placeholder),
}

/// A parsed template. Made only by [`Template::parse`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pieces: Vec<Piece>,
}

impl Template {
    /// The template of `text`.
    ///
    /// # Errors
    ///
    /// The [`TemplateFault`] of the first brace that does not read.
    pub fn parse(text: &str) -> Result<Template, TemplateFault> {
        let mut pieces = Vec::new();
        let mut literal = String::new();
        let mut chars = text.chars().enumerate();
        while let Some((at, character)) = chars.next() {
            match character {
                '{' => {
                    let mut name = String::new();
                    let mut closed = Closed::No;
                    for (_, inner) in chars.by_ref() {
                        if inner == '}' {
                            closed = Closed::Yes;
                            break;
                        }
                        name.push(inner);
                    }
                    if closed == Closed::No {
                        return Err(TemplateFault::Unclosed { at });
                    }
                    let slot = Placeholder::named(name.trim()).ok_or(TemplateFault::Unknown { name })?;
                    if !literal.is_empty() {
                        pieces.push(Piece::Text(std::mem::take(&mut literal)));
                    }
                    pieces.push(Piece::Slot(slot));
                }
                '}' => return Err(TemplateFault::StrayBrace { at }),
                other => literal.push(other),
            }
        }
        if !literal.is_empty() {
            pieces.push(Piece::Text(literal));
        }
        Ok(Template { pieces })
    }

    /// Whether the template names `placeholder`.
    #[must_use]
    pub fn mentions(&self, placeholder: Placeholder) -> bool {
        self.pieces.contains(&Piece::Slot(placeholder))
    }

    /// The text with every placeholder filled by `value`.
    pub(crate) fn fill<F>(&self, mut value: F) -> Result<String, PostRefusal>
    where
        F: FnMut(Placeholder) -> Result<String, PostRefusal>,
    {
        let mut text = String::new();
        for piece in &self.pieces {
            match piece {
                Piece::Text(literal) => text.push_str(literal),
                Piece::Slot(slot) => text.push_str(&value(*slot)?),
            }
        }
        Ok(text)
    }
}

/// Whether the brace being read was closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Closed {
    /// A `}` came.
    Yes,
    /// The text ended first.
    No,
}
