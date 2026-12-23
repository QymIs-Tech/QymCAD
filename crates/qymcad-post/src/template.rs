//! A block template of a controller: text with closed placeholders (`T{tool.number} M6`), parsed once when the
//! controller file is read and filled by the engine.
//!
//! One job: the grammar of a template. A placeholder is a name between `{` and `}`, taken from the closed list
//! [`Placeholder::ALL`]; a name not on it, a `{` never closed and a `}` never opened are refused when the file is
//! read, so a template that reads never writes an empty hole or a brace into a program. There is no condition, loop or
//! expression: what a template cannot say is a plugin's job, never the template's.
//!
//! The call of a drilling cycle ([`CycleCall`]) is a text of the same grammar with a list of its own, [`CycleValue`]:
//! the levels and the rates of one cycle, which no block outside it has.

use crate::{CycleName, PostRefusal};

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
}

impl Named for Placeholder {
    fn named(name: &str) -> Option<Placeholder> {
        Placeholder::ALL.into_iter().find(|placeholder| placeholder.name() == name)
    }
}

/// A value the call of a drilling cycle may name. The levels are places along Z in the units of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CycleValue {
    /// `{cycle.back}`: where the tool returns after a hole.
    Back,
    /// `{cycle.retract}`: the plane it feeds down from.
    Retract,
    /// `{cycle.bottom}`: the deepest it goes.
    Bottom,
    /// `{cycle.first}`: the bottom of the first peck, no deeper than the hole.
    First,
    /// `{cycle.dwell}`: the pause at the bottom, in the unit and the format of the dwell word.
    Dwell,
    /// `{cycle.pitch}`: the pitch of the thread a tap cuts, in millimetres whatever the units of the program.
    Pitch,
    /// `{cycle.feed}`: the feed down, per minute.
    Feed,
    /// `{cycle.speed}`: the speed of the spindle, turns a minute.
    Speed,
}

impl CycleValue {
    /// Every value.
    pub const ALL: [CycleValue; 8] = [
        CycleValue::Back,
        CycleValue::Retract,
        CycleValue::Bottom,
        CycleValue::First,
        CycleValue::Dwell,
        CycleValue::Pitch,
        CycleValue::Feed,
        CycleValue::Speed,
    ];

    /// The name written between the braces.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            CycleValue::Back => "cycle.back",
            CycleValue::Retract => "cycle.retract",
            CycleValue::Bottom => "cycle.bottom",
            CycleValue::First => "cycle.first",
            CycleValue::Dwell => "cycle.dwell",
            CycleValue::Pitch => "cycle.pitch",
            CycleValue::Feed => "cycle.feed",
            CycleValue::Speed => "cycle.speed",
        }
    }

    /// Whether the cycle `cycle` has the value: a peck in the cycles that peck, a pause in those that pause, a pitch in
    /// a tap, the others in every cycle.
    #[must_use]
    pub const fn stands_in(self, cycle: CycleName) -> bool {
        match self {
            CycleValue::Back | CycleValue::Retract | CycleValue::Bottom | CycleValue::Feed | CycleValue::Speed => true,
            CycleValue::First => matches!(cycle, CycleName::Peck | CycleName::ChipBreak),
            CycleValue::Dwell => matches!(cycle, CycleName::DrillDwell | CycleName::FeedOutDwell),
            CycleValue::Pitch => matches!(cycle, CycleName::Tap | CycleName::TapLeft),
        }
    }
}

impl Named for CycleValue {
    fn named(name: &str) -> Option<CycleValue> {
        CycleValue::ALL.into_iter().find(|value| value.name() == name)
    }
}

/// A closed list of values a text may name.
trait Named: Copy + PartialEq {
    /// The value written as `name`; none for a name not on the list.
    fn named(name: &str) -> Option<Self>;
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

/// One piece of a text with values of the list `V`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece<V> {
    /// Text written as it stands.
    Text(String),
    /// A value filled in by the engine.
    Slot(V),
}

/// A text with values of the list `V` between braces: the one grammar of a block template and of a call of a cycle.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Slotted<V> {
    pieces: Vec<Piece<V>>,
}

impl<V: Named> Slotted<V> {
    /// The pieces of `text`, or the fault of the first brace that does not read.
    fn parse(text: &str) -> Result<Slotted<V>, TemplateFault> {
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
                    let slot = V::named(name.trim()).ok_or(TemplateFault::Unknown { name })?;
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
        Ok(Slotted { pieces })
    }

    /// Whether the text names `value`.
    fn mentions(&self, value: V) -> bool {
        self.pieces.contains(&Piece::Slot(value))
    }

    /// The text with every value filled by `value`.
    fn fill<F>(&self, mut value: F) -> Result<String, PostRefusal>
    where
        F: FnMut(V) -> Result<String, PostRefusal>,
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

/// A parsed template. Made only by [`Template::parse`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    text: Slotted<Placeholder>,
}

impl Template {
    /// The template of `text`.
    ///
    /// # Errors
    ///
    /// The [`TemplateFault`] of the first brace that does not read.
    pub fn parse(text: &str) -> Result<Template, TemplateFault> {
        Slotted::parse(text).map(|text| Template { text })
    }

    /// Whether the template names `placeholder`.
    #[must_use]
    pub fn mentions(&self, placeholder: Placeholder) -> bool {
        self.text.mentions(placeholder)
    }

    /// The text with every placeholder filled by `value`.
    pub(crate) fn fill<F>(&self, value: F) -> Result<String, PostRefusal>
    where
        F: FnMut(Placeholder) -> Result<String, PostRefusal>,
    {
        self.text.fill(value)
    }
}

/// The parsed call of a drilling cycle. Made only by [`CycleCall::parse`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CycleCall {
    text: Slotted<CycleValue>,
}

impl CycleCall {
    /// The call `text` of the cycle `cycle`, or the fault of the first brace that does not read; a value the cycle has
    /// none of ([`CycleValue::stands_in`]) is a name not on its list.
    pub(crate) fn parse(text: &str, cycle: CycleName) -> Result<CycleCall, TemplateFault> {
        let text = Slotted::parse(text)?;
        let stranger = CycleValue::ALL.into_iter().find(|value| text.mentions(*value) && !value.stands_in(cycle));
        match stranger {
            Some(value) => Err(TemplateFault::Unknown { name: value.name().to_owned() }),
            None => Ok(CycleCall { text }),
        }
    }

    /// Whether the call names `value`.
    pub(crate) fn mentions(&self, value: CycleValue) -> bool {
        self.text.mentions(value)
    }

    /// The call with every value filled by `value`.
    pub(crate) fn fill<F>(&self, value: F) -> Result<String, PostRefusal>
    where
        F: FnMut(CycleValue) -> Result<String, PostRefusal>,
    {
        self.text.fill(value)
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
