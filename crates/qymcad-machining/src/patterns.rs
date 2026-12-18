//! THE COPIES OF OPERATIONS AS THE TOOL "PATTERN" ASKS THEM: the kind chosen - once, in a row, in a grid, round a
//! centre - and its numbers typed, read into the copies of the CAM's data ([`OpCopies`]) by the numbers of a pattern
//! of the CAD ([`PatternNumbers`]). The one job owned here: the reading of a request of the tool.

use qymcad_cam::{CopiesAsk, OpCopies, OperationId};
use qymcad_doc::{PatternNumbers, Refusal, RowNumbers};
use qymcad_math::{Angle, Point2, Vec2};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::SectionRequest;
use qymcad_value::CountRange;

use crate::named::{chosen_in, every_named};
use crate::section::{told, typed};
use crate::setup_stock::Offer;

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
/// The kinds, as the bar lists them.
pub(crate) const KINDS: [Offer; 4] = [
    Offer { code: ROW, word: key!("cam-copies-row") },
    Offer { code: GRID, word: key!("cam-copies-grid") },
    Offer { code: TURN, word: key!("cam-copies-turn") },
    Offer { code: ONCE, word: key!("cam-copies-once") },
];

/// The most copies along one direction a field takes: the law of the copies bounds their product
/// ([`OpCopies::refused`]).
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
}

impl Said for CopiesSaid {
    fn phrase(&self) -> Phrase {
        match self {
            CopiesSaid::NotANumber => Phrase::new(key!("cam-copies-not-a-number")),
            CopiesSaid::NoOperation => Phrase::new(key!("cam-copies-no-operation")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CopiesSaid::NotANumber => Tone::Refusal,
            CopiesSaid::NoOperation => Tone::Info,
        }
    }
}

/// THE COPIES `request` ASKS of the operations it names.
///
/// # Errors
///
/// No operation named; a number typed that is no number. The law of the copies is the section's
/// ([`OpCopies::refused`]).
pub(crate) fn copies_asked(request: &SectionRequest) -> Result<CopiesAsk, Refusal> {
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
    Ok(CopiesAsk { rows, copies })
}
