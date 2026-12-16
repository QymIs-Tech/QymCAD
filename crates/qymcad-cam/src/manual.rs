//! A manual step of the plan: words for the machinist between the operations of a setup ("turn the clamp", "check the
//! tool"). The one job owned here: the step as the section keeps it, its words checked where they enter, and the rows
//! of the plan - operations and manual steps in one order - with the form a file keeps them in.

use serde::{Deserialize, Serialize};

use crate::{CamOperation, OperationEntry, OperationId, SetupId};

/// The most characters the words of a step hold: three lines of a comment of GRBL, whose line takes 79.
const MOST_CHARACTERS: u32 = 200;

/// The characters that take no width and are not spaces of Unicode: words of these alone are a blank row.
const UNSEEN: [char; 3] = ['\u{200b}', '\u{2060}', '\u{feff}'];

/// `text` ON ONE LINE, as words the person types for a row of the plan are kept: a break of a line, a tab or another
/// control character is a space, as a space of no width is; spaces run together are one, those at the ends left out.
pub(crate) fn one_line(text: &str) -> String {
    let words: Vec<&str> = text
        .split(|letter: char| letter.is_whitespace() || letter.is_control() || UNSEEN.contains(&letter))
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" ")
}

/// THE WORDS OF A MANUAL STEP: one line, not blank, its words one space apart, at most 200 characters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "WordsStored", into = "WordsStored")]
pub struct StepWords(String);

impl StepWords {
    /// The words `text` gives on one line ([`one_line`]).
    ///
    /// # Errors
    ///
    /// [`crate::CamRefusal::StepBlank`] for no words, [`crate::CamRefusal::StepTooLong`].
    pub fn new(text: &str) -> Result<StepWords, crate::CamRefusal> {
        let line = one_line(text);
        if line.is_empty() {
            return Err(crate::CamRefusal::StepBlank);
        }
        if u32::try_from(line.chars().count()).map_or(true, |count| count > MOST_CHARACTERS) {
            return Err(crate::CamRefusal::StepTooLong { most: MOST_CHARACTERS });
        }
        Ok(StepWords(line))
    }

    /// The words.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The words as a file keeps them.
#[derive(Serialize, Deserialize)]
#[serde(transparent)]
struct WordsStored(String);

impl TryFrom<WordsStored> for StepWords {
    type Error = crate::codec::StoredFault;

    /// Words a file keeps, checked as typed ones are.
    fn try_from(stored: WordsStored) -> Result<StepWords, crate::codec::StoredFault> {
        StepWords::new(&stored.0).map_err(|_| crate::codec::StoredFault::BadWords)
    }
}

impl From<StepWords> for WordsStored {
    fn from(words: StepWords) -> WordsStored {
        WordsStored(words.0)
    }
}

/// A manual step: the setup it stands in and its words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualStep {
    /// The setup.
    pub setup: SetupId,
    /// What the machinist does.
    pub words: StepWords,
}

/// What a row of the plan does.
#[derive(Clone, Debug, PartialEq)]
pub enum PlanRow {
    /// An operation, cut by the machine.
    Operation(Box<CamOperation>),
    /// A step done by hand.
    Manual(ManualStep),
}

impl PlanRow {
    /// The setup the row stands in.
    #[must_use]
    pub fn setup(&self) -> SetupId {
        match self {
            PlanRow::Operation(op) => op.setup,
            PlanRow::Manual(step) => step.setup,
        }
    }

    /// Puts the row into the setup `setup`.
    pub(crate) fn put_into(&mut self, setup: SetupId) {
        match self {
            PlanRow::Operation(op) => op.setup = setup,
            PlanRow::Manual(step) => step.setup = setup,
        }
    }

    /// The operation, of a row that is one.
    #[must_use]
    pub fn operation(&self) -> Option<&CamOperation> {
        match self {
            PlanRow::Operation(op) => Some(op),
            PlanRow::Manual(_) => None,
        }
    }

    /// The manual step, of a row that is one.
    #[must_use]
    pub fn manual(&self) -> Option<&ManualStep> {
        match self {
            PlanRow::Operation(_) => None,
            PlanRow::Manual(step) => Some(step),
        }
    }
}

/// WHETHER A ROW OF THE PLAN IS WORKED - cut, timed and written into a program - or left out of all three and kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowUse {
    /// Worked.
    #[default]
    Worked,
    /// Left out.
    Suppressed,
}

impl RowUse {
    /// Whether it is the use a file leaves unsaid.
    #[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
    fn unsaid(&self) -> bool {
        *self == RowUse::default()
    }
}

/// One row of the plan with its id.
#[derive(Clone, Copy, Debug)]
pub struct RowEntry<'a> {
    /// The id: an operation and a manual step are numbered by one counter, so a row is named by it alone.
    pub id: OperationId,
    /// Whether it is worked.
    pub used: RowUse,
    /// The row.
    pub row: &'a PlanRow,
}

impl<'a> RowEntry<'a> {
    /// The row as an operation with its id, when it is one.
    #[must_use]
    pub fn operation(self) -> Option<OperationEntry<'a>> {
        self.row.operation().map(|op| OperationEntry { id: self.id, op })
    }
}

/// THE STEPS DONE BY HAND AROUND AN OPERATION, in their order: what its program says before its first move and after
/// its last.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct StepsAround {
    /// The steps between the operation before it in its setup and it.
    pub before: Vec<StepWords>,
    /// The steps after it, when it is the last operation of its setup: no program after it would say them.
    pub after: Vec<StepWords>,
}

/// A row as the section keeps it: its id beside it, in the order of the plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RowStored", into = "RowStored")]
pub(crate) struct HeldRow {
    /// The id.
    pub(crate) id: OperationId,
    /// Whether it is worked.
    pub(crate) used: RowUse,
    /// The row.
    pub(crate) row: PlanRow,
}

/// A row as a file keeps it: an operation under `op`, as every version before the manual steps wrote it, or a step
/// under `manual`; a row left out says so, one worked says nothing, as before any could be left out.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RowStored {
    id: OperationId,
    #[serde(default, skip_serializing_if = "RowUse::unsaid")]
    used: RowUse,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "crate::codec::write_bare",
        deserialize_with = "crate::codec::bare"
    )]
    op: Option<CamOperation>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "crate::codec::write_bare",
        deserialize_with = "crate::codec::bare"
    )]
    manual: Option<ManualStep>,
}

impl TryFrom<RowStored> for HeldRow {
    type Error = crate::codec::StoredFault;

    fn try_from(stored: RowStored) -> Result<HeldRow, crate::codec::StoredFault> {
        let row = match (stored.op, stored.manual) {
            (Some(op), None) => PlanRow::Operation(Box::new(op)),
            (None, Some(step)) => PlanRow::Manual(step),
            (Some(_), Some(_)) | (None, None) => return Err(crate::codec::StoredFault::NoRow),
        };
        Ok(HeldRow { id: stored.id, used: stored.used, row })
    }
}

impl From<HeldRow> for RowStored {
    fn from(held: HeldRow) -> RowStored {
        let (op, manual) = match held.row {
            PlanRow::Operation(op) => (Some(*op), None),
            PlanRow::Manual(step) => (None, Some(step)),
        };
        RowStored { id: held.id, used: held.used, op, manual }
    }
}
