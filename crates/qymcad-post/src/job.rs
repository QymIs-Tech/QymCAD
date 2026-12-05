//! What one file is written from: the program of one operation, what names it, and the words that say a name.
//!
//! One operation is one file: the job is the program of that operation, its name and number
//! (the O-word), its units and its work offset. The post knows no document and no screen; a name made by the program
//! (a phrase) is said by the caller's words, which the interface owns.

use qymcad_phrase::DisplayName;
use qymcad_toolpath::Program;

/// The units a program is written in. The toolpath is millimetres; an inch program has every length and feed
/// divided by 25.4 as it is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramUnits {
    /// Millimetres (`G21`).
    Millimetres,
    /// Inches (`G20`).
    Inches,
}

/// The work offset of the setup, counted from 1 (`G54`). Made only by [`WorkOffset::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkOffset {
    index: u16,
}

impl WorkOffset {
    /// The first work offset (`G54`).
    pub const FIRST: WorkOffset = WorkOffset { index: 1 };

    /// The work offset of `index`, from 1; none for zero.
    #[must_use]
    pub fn new(index: u16) -> Option<WorkOffset> {
        (index > 0).then_some(WorkOffset { index })
    }

    /// The index, from 1.
    #[must_use]
    pub fn index(self) -> u16 {
        self.index
    }
}

/// What names a program and how it is measured.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgramInfo {
    /// The name of the operation.
    pub name: DisplayName,
    /// The program number (the O-word on the controllers that write one).
    pub number: u32,
    /// The units the program is written in.
    pub units: ProgramUnits,
    /// The work offset of the setup.
    pub offset: WorkOffset,
}

/// The text of a name, in the person's language: the interface's words implement it, so a name the program made
/// (a phrase) reaches the file in the words the person reads, and the post holds no words of its own.
pub trait NameText {
    /// The text of `name`.
    fn text(&self, name: &DisplayName) -> String;
}

/// One file to write.
#[derive(Clone, Copy)]
pub struct Job<'a> {
    /// The steps of the operation.
    pub program: &'a Program,
    /// What names the program.
    pub info: &'a ProgramInfo,
    /// The words that say a name.
    pub names: &'a dyn NameText,
}
