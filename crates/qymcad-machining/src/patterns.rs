//! THE COPIES OF OPERATIONS AS THE TOOL "PATTERN" ASKS THEM: the kind chosen - once, in a row, in a grid, round a
//! centre, at the points of a sketch - and its numbers typed or its points picked, read into the copies of the CAM's
//! data ([`OpCopies`]) by the numbers of a pattern of the CAD ([`PatternNumbers`]), and copies laid shown in the same
//! fields. The one job owned here: the fields of the copies, read and shown.

use qymcad_cam::{CopiesAsk, CopiesOrder, OpCopies, OperationId};
use qymcad_doc::{PatternNumbers, Refusal, RowNumbers};
use qymcad_math::{Angle, Point2, Vec2};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::{SectionRequest, SlotValue};
use qymcad_value::{CountRange, real};

use crate::chain::ChainRead;
use crate::named::{chosen_in, every_named};
use crate::section::{told, typed};
use crate::setup_stock::Offer;
use crate::taken::sketch_picks;

/// The group of the kind of the copies.
pub(crate) const KIND: &str = "copies";
/// Cut once: the copies taken off.
pub(crate) const ONCE: &str = "once";
/// In a row.
pub(crate) const ROW: &str = "row";
/// In a grid of rows.
pub(crate) const GRID: &str = "grid";
/// Round a centre.
pub(crate) const TURN: &str = "turn";
/// At the points of a sketch.
pub(crate) const POINTS: &str = "points";
/// The kinds, as the bar lists them.
pub(crate) const KINDS: [Offer; 5] = [
    Offer { code: ROW, word: key!("cam-copies-row") },
    Offer { code: GRID, word: key!("cam-copies-grid") },
    Offer { code: TURN, word: key!("cam-copies-turn") },
    Offer { code: POINTS, word: key!("cam-copies-points") },
    Offer { code: ONCE, word: key!("cam-copies-once") },
];

/// The group of the order the copies are cut in.
pub(crate) const ORDER: &str = "copies-order";
/// Each operation at all its copies.
pub(crate) const EACH: &str = "each";
/// All the operations at one copy, then at the next.
pub(crate) const WHOLE: &str = "whole";
/// The orders, as the bar lists them.
pub(crate) const ORDERS: [Offer; 2] = [
    Offer { code: EACH, word: key!("cam-copies-order-each") },
    Offer { code: WHOLE, word: key!("cam-copies-order-whole") },
];

/// The most copies along one direction an operation holds: the law of the copies bounds their product
/// ([`OpCopies::refused`]). A count typed stops sooner, at [`qymcad_value::Limits::MAX_PATTERN_ALONG`], as in every
/// pattern.
pub(crate) const MOST_COUNT: u32 = 2_000;

/// The field of the count of a row, or of a turn.
pub(crate) const COUNT: &str = "count";
/// The field of the step of a row along X.
pub(crate) const STEP_X: &str = "step-x";
/// The field of the step of a row along Y.
pub(crate) const STEP_Y: &str = "step-y";
/// The field of the count of the rows of a grid.
pub(crate) const ROWS: &str = "rows";
/// The field of the step from a row of a grid to the next, along X.
pub(crate) const ROW_STEP_X: &str = "row-step-x";
/// The field of the step from a row of a grid to the next, along Y.
pub(crate) const ROW_STEP_Y: &str = "row-step-y";
/// The field of the angle a turn spreads over.
pub(crate) const ANGLE: &str = "angle";
/// The field of the centre of a turn, along X.
pub(crate) const CENTRE_X: &str = "centre-x";
/// The field of the centre of a turn, along Y.
pub(crate) const CENTRE_Y: &str = "centre-y";

/// What is said of the copies asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CopiesSaid {
    /// A number typed is no number.
    NotANumber,
    /// No operation is selected.
    NoOperation,
    /// The operations to stand at points lie in two setups, whose axes differ.
    TwoSetups,
}

impl Said for CopiesSaid {
    fn phrase(&self) -> Phrase {
        match self {
            CopiesSaid::NotANumber => Phrase::new(key!("cam-copies-not-a-number")),
            CopiesSaid::NoOperation => Phrase::new(key!("cam-copies-no-operation")),
            CopiesSaid::TwoSetups => Phrase::new(key!("cam-copies-two-setups")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CopiesSaid::NotANumber | CopiesSaid::TwoSetups => Tone::Refusal,
            CopiesSaid::NoOperation => Tone::Info,
        }
    }
}

/// A field of the copies as the tool shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FieldShown {
    /// The code of the field.
    pub(crate) code: &'static str,
    /// Its number, in the unit of the field: mm, degrees, a count.
    pub(crate) number: f64,
}

/// Copies laid as the tool shows them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CopiesShown {
    /// The code of the kind chosen.
    pub(crate) kind: &'static str,
    /// The fields of that kind.
    pub(crate) fields: Vec<FieldShown>,
    /// The picks of the slot of the points; none for a kind of numbers.
    pub(crate) picks: Vec<SlotValue>,
}

/// THE COPIES `copies` AS THE TOOL SHOWS THEM, the inverse of [`copies_asked`]: shown and read back they are the same
/// copies.
pub(crate) fn copies_shown(copies: &OpCopies) -> CopiesShown {
    let field = |code, number| FieldShown { code, number };
    let row =
        |row: &RowNumbers| vec![field(COUNT, real(row.count)), field(STEP_X, row.step.x), field(STEP_Y, row.step.y)];
    let numbers = |kind, fields| CopiesShown { kind, fields, picks: Vec::new() };
    match copies {
        OpCopies::One => numbers(ONCE, Vec::new()),
        OpCopies::Laid(PatternNumbers::Linear { first, second: None }) => numbers(ROW, row(first)),
        OpCopies::Laid(PatternNumbers::Linear { first, second: Some(rows) }) => {
            let mut fields = row(first);
            fields.push(field(ROWS, real(rows.count)));
            fields.push(field(ROW_STEP_X, rows.step.x));
            fields.push(field(ROW_STEP_Y, rows.step.y));
            numbers(GRID, fields)
        }
        OpCopies::Laid(PatternNumbers::Circular { centre, count, total }) => {
            let count = field(COUNT, real(*count));
            let angle = field(ANGLE, total.to_degrees());
            numbers(TURN, vec![count, angle, field(CENTRE_X, centre.x), field(CENTRE_Y, centre.y)])
        }
        OpCopies::AtPoints(points) => {
            CopiesShown { kind: POINTS, fields: Vec::new(), picks: sketch_picks(&points.picks) }
        }
    }
}

/// THE COPIES `request` ASKS of the operations it names.
///
/// # Errors
///
/// No operation named; a number typed that is no number; the refusal of [`crate::pattern_points::points_asked`]. The
/// law of the copies is the section's ([`OpCopies::refused`]).
pub(crate) fn copies_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<CopiesAsk, Refusal> {
    let rows: Vec<OperationId> = every_named(request);
    if rows.is_empty() {
        return Err(told(&CopiesSaid::NoOperation));
    }
    let number = |field: &str, first: f64| -> Result<f64, Refusal> {
        Ok(typed(request, field, &CopiesSaid::NotANumber)?.unwrap_or(first))
    };
    let count = |field: &str| -> Result<usize, Refusal> {
        let most = CountRange { min: 1, max: MOST_COUNT };
        let whole = qymcad_value::count_of(number(field, 2.0)?, most).ok_or_else(|| told(&CopiesSaid::NotANumber))?;
        usize::try_from(whole).map_err(|_| told(&CopiesSaid::NotANumber))
    };
    let row = |count_field: &str, x: &str, y: &str| -> Result<RowNumbers, Refusal> {
        Ok(RowNumbers { count: count(count_field)?, step: Vec2 { x: number(x, 0.0)?, y: number(y, 0.0)? } })
    };
    let kind = chosen_in(&request.choices, KIND).map_or(ROW, |chosen| chosen.choice.as_str());
    let copies = match kind {
        ONCE => OpCopies::One,
        POINTS => crate::pattern_points::points_asked(request, &rows, read)?,
        GRID => OpCopies::Laid(PatternNumbers::Linear {
            first: row(COUNT, STEP_X, STEP_Y)?,
            second: Some(row(ROWS, ROW_STEP_X, ROW_STEP_Y)?),
        }),
        TURN => OpCopies::Laid(PatternNumbers::Circular {
            centre: Point2 { x: number(CENTRE_X, 0.0)?, y: number(CENTRE_Y, 0.0)? },
            count: count(COUNT)?,
            total: Angle::degrees(number(ANGLE, 360.0)?),
        }),
        _ => OpCopies::Laid(PatternNumbers::Linear { first: row(COUNT, STEP_X, STEP_Y)?, second: None }),
    };
    // operations cut once have no copies to order
    let order = match chosen_in(&request.choices, ORDER).map(|chosen| chosen.choice.as_str()) {
        Some(WHOLE) if !copies.is_one() => CopiesOrder::WholePart,
        _ => CopiesOrder::EachOperation,
    };
    Ok(CopiesAsk { rows, copies, order })
}
