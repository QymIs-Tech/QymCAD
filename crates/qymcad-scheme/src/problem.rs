//! Why a scheme file was not read, or a change of a scheme not made, and how each is said.

use qymcad_home::RonWrong;
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

/// One of the shading numbers of a scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadingPart {
    /// The floor of bodies.
    FloorBody,
    /// The floor of the sketcher mesh.
    FloorMesh,
    /// The floor of the view cube.
    FloorViewcube,
    /// The lightening of a body colour.
    Lighten,
    /// The saturation raised with it.
    Saturate,
}

impl ShadingPart {
    /// Every shading number, in the order of the editor.
    pub const ALL: &'static [ShadingPart] = &[
        ShadingPart::FloorBody,
        ShadingPart::FloorMesh,
        ShadingPart::FloorViewcube,
        ShadingPart::Lighten,
        ShadingPart::Saturate,
    ];

    /// The catalogue key of the line saying what the number does, shown when its slider is pointed at.
    #[must_use]
    pub const fn hint(self) -> Key {
        match self {
            ShadingPart::FloorBody => key!("scheme-shade-body-hint"),
            ShadingPart::FloorMesh => key!("scheme-shade-mesh-hint"),
            ShadingPart::FloorViewcube => key!("scheme-shade-viewcube-hint"),
            ShadingPart::Lighten => key!("scheme-body-lighten-hint"),
            ShadingPart::Saturate => key!("scheme-body-saturate-hint"),
        }
    }

    /// The catalogue key of the number's caption in the editor.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            ShadingPart::FloorBody => key!("scheme-shade-body"),
            ShadingPart::FloorMesh => key!("scheme-shade-mesh"),
            ShadingPart::FloorViewcube => key!("scheme-shade-viewcube"),
            ShadingPart::Lighten => key!("scheme-body-lighten"),
            ShadingPart::Saturate => key!("scheme-body-saturate"),
        }
    }
}

/// Why a scheme file was refused or a change of a scheme not made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemeProblem {
    /// A folder was given where a scheme is one file.
    NotAFile,
    /// The file is larger than any scheme.
    TooBig {
        /// The largest scheme file read, in bytes.
        limit: u64,
    },
    /// The file is not text.
    NotText,
    /// The text is not a scheme in RON.
    NotRon {
        /// The line of the fault, from 1.
        line: usize,
        /// The column of the fault, from 1.
        column: usize,
        /// What is wrong there.
        wrong: RonWrong,
    },
    /// The file has neither an id nor a name to know it by (or the one it has holds a control character).
    NoIdNorName,
    /// A colour name the program does not know (a typo, or a role of another program).
    UnknownColour {
        /// The name as written.
        name: String,
    },
    /// A shading number outside 0..=1.
    ShadingOutOfRange {
        /// Which number.
        part: ShadingPart,
    },
    /// A blank name.
    NameEmpty,
    /// A built-in scheme is copied, never changed.
    BuiltInIsFixed,
    /// Every numbered copy id of the scheme is taken.
    NoFreeId,
    /// The scheme could not be written as text.
    NotWritten,
}

impl SchemeProblem {
    /// The catalogue key of the problem.
    #[must_use]
    pub const fn key(&self) -> Key {
        match self {
            SchemeProblem::NotAFile => key!("scheme-not-a-file"),
            SchemeProblem::TooBig { .. } => key!("scheme-too-big"),
            SchemeProblem::NotText => key!("scheme-not-text"),
            SchemeProblem::NotRon { .. } => key!("scheme-not-ron"),
            SchemeProblem::NoIdNorName => key!("scheme-no-id-nor-name"),
            SchemeProblem::UnknownColour { .. } => key!("scheme-unknown-colour"),
            SchemeProblem::ShadingOutOfRange { .. } => key!("scheme-shading-out-of-range"),
            SchemeProblem::NameEmpty => key!("scheme-name-empty"),
            SchemeProblem::BuiltInIsFixed => key!("scheme-built-in-is-fixed"),
            SchemeProblem::NoFreeId => key!("scheme-no-free-id"),
            SchemeProblem::NotWritten => key!("scheme-not-written"),
        }
    }
}

impl Said for SchemeProblem {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            SchemeProblem::TooBig { limit } => phrase.with("limit", Arg::count(*limit)),
            SchemeProblem::NotRon { line, column, wrong } => phrase
                .with("line", Arg::count(u64::try_from(*line).unwrap_or(u64::MAX)))
                .with("column", Arg::count(u64::try_from(*column).unwrap_or(u64::MAX)))
                .with("wrong", wrong.said()),
            SchemeProblem::UnknownColour { name } => phrase.with("name", Arg::Text(name.clone())),
            SchemeProblem::ShadingOutOfRange { part } => {
                phrase.with("what", Arg::Phrase(Box::new(Phrase::new(part.key()))))
            }
            SchemeProblem::NotAFile
            | SchemeProblem::NotText
            | SchemeProblem::NoIdNorName
            | SchemeProblem::NameEmpty
            | SchemeProblem::BuiltInIsFixed
            | SchemeProblem::NoFreeId
            | SchemeProblem::NotWritten => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SchemeProblem::NotAFile
            | SchemeProblem::TooBig { .. }
            | SchemeProblem::NotText
            | SchemeProblem::NotRon { .. }
            | SchemeProblem::NoIdNorName
            | SchemeProblem::UnknownColour { .. }
            | SchemeProblem::ShadingOutOfRange { .. }
            | SchemeProblem::NameEmpty
            | SchemeProblem::BuiltInIsFixed
            | SchemeProblem::NoFreeId => Tone::Refusal,
            SchemeProblem::NotWritten => Tone::Error,
        }
    }
}
