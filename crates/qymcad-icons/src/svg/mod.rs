//! The SVG policy of icon themes: one rule set, checked by [`check_svg`] and cleaned to by [`clean_svg`].
//!
//! The checker and the cleaner ask the same predicates (`rules`): an element or an attribute the checker refuses is
//! exactly one the cleaner removes. When the two kept their own lists they drifted (`ns:` against `nsN:`, `xml:base`
//! refused and never cleaned), and a file the cleaner "fixed" was still refused.

mod check;
mod clean;
pub(crate) mod rules;

pub use check::check_svg;
pub use clean::clean_svg;

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

/// What an SVG is for: an icon is square, small and may use colour tokens; artwork (a theme's preview) is neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgUse {
    /// An icon: at most 512 KiB, a square view box (aspect within 0.95..1.05), colour tokens checked.
    Icon,
    /// Artwork: at most 2 MiB, any positive view box.
    Artwork,
}

impl SvgUse {
    /// The largest file of this use. 512 KiB is far past any hand-drawn icon (the built-in ones are under 8 KiB); a
    /// file past it is generated junk or an embedded raster.
    #[must_use]
    pub const fn max_bytes(self) -> usize {
        match self {
            SvgUse::Icon => 512 * 1024,
            SvgUse::Artwork => 2 * 1024 * 1024,
        }
    }
}

/// Why an SVG is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SvgFault {
    /// Larger than its use allows.
    TooBig {
        /// The limit in bytes.
        limit: usize,
    },
    /// Not UTF-8.
    NotUtf8,
    /// A NUL byte.
    NulByte,
    /// A `javascript:` address.
    Script,
    /// Not well-formed XML.
    NotXml,
    /// A closing tag with nothing open.
    UnexpectedClose,
    /// Text, CDATA or a reference outside the root element.
    OutsideRoot,
    /// An entity that is not one of the five XML predefines nor a character reference.
    UndeclaredEntity,
    /// A DOCTYPE or entity declaration.
    Doctype,
    /// A processing instruction.
    ProcessingInstruction,
    /// No `<svg>` root.
    MissingRoot,
    /// The root is not closed.
    UnclosedRoot,
    /// More than one root element.
    MultipleRoots,
    /// The root is another element.
    RootNotSvg {
        /// The element found.
        found: String,
    },
    /// An embedded raster image (`<image>` or a `data:image/` address).
    RasterImage,
    /// An element the policy forbids (script, foreign object, editor metadata).
    ForbiddenElement {
        /// The element.
        name: String,
    },
    /// An event handler attribute (`onclick`).
    EventHandler {
        /// The attribute.
        name: String,
    },
    /// `xml:base`, which redirects every relative reference.
    XmlBase,
    /// A reference outside the file; only a local fragment such as `#shape` is allowed.
    ExternalReference,
    /// An attribute of an editor's metadata.
    EditorAttribute {
        /// The attribute.
        name: String,
    },
    /// A namespace of an editor's metadata.
    EditorNamespace {
        /// The namespace attribute.
        name: String,
    },
    /// A CSS `@import` or `url()` outside the file.
    ExternalCss,
    /// No `viewBox` on the root.
    MissingViewBox,
    /// A `viewBox` that is not four finite numbers.
    BadViewBox,
    /// A `viewBox` without a positive width and height.
    EmptyViewBox,
    /// An icon whose `viewBox` is not square.
    NotSquare,
    /// `var()` nested deeper than ten levels.
    TokensTooDeep,
    /// A `var(` without its closing parenthesis.
    TokenUnclosed,
    /// A colour token without a fallback colour: a theme must draw without the program's palette too.
    TokenWithoutFallback,
    /// A colour variable not written `--name`.
    TokenNotDashed,
    /// A colour token the program does not have.
    UnknownToken {
        /// The token as written.
        token: String,
    },
    /// A file the cleaner cannot make pass: what is wrong is not something it removes.
    NeedsManualRepair,
}

impl SvgFault {
    /// The catalogue key of the fault.
    #[must_use]
    pub const fn key(&self) -> Key {
        match self {
            SvgFault::TooBig { .. } => key!("icon-svg-too-big"),
            SvgFault::NotUtf8 => key!("icon-svg-not-utf8"),
            SvgFault::NulByte => key!("icon-svg-nul-byte"),
            SvgFault::Script => key!("icon-svg-script"),
            SvgFault::NotXml => key!("icon-svg-not-xml"),
            SvgFault::UnexpectedClose => key!("icon-svg-unexpected-close"),
            SvgFault::OutsideRoot => key!("icon-svg-outside-root"),
            SvgFault::UndeclaredEntity => key!("icon-svg-undeclared-entity"),
            SvgFault::Doctype => key!("icon-svg-doctype"),
            SvgFault::ProcessingInstruction => key!("icon-svg-processing-instruction"),
            SvgFault::MissingRoot => key!("icon-svg-missing-root"),
            SvgFault::UnclosedRoot => key!("icon-svg-unclosed-root"),
            SvgFault::MultipleRoots => key!("icon-svg-multiple-roots"),
            SvgFault::RootNotSvg { .. } => key!("icon-svg-root-not-svg"),
            SvgFault::RasterImage => key!("icon-svg-raster-image"),
            SvgFault::ForbiddenElement { .. } => key!("icon-svg-forbidden-element"),
            SvgFault::EventHandler { .. } => key!("icon-svg-event-handler"),
            SvgFault::XmlBase => key!("icon-svg-xml-base"),
            SvgFault::ExternalReference => key!("icon-svg-external-reference"),
            SvgFault::EditorAttribute { .. } => key!("icon-svg-editor-attribute"),
            SvgFault::EditorNamespace { .. } => key!("icon-svg-editor-namespace"),
            SvgFault::ExternalCss => key!("icon-svg-external-css"),
            SvgFault::MissingViewBox => key!("icon-svg-missing-viewbox"),
            SvgFault::BadViewBox => key!("icon-svg-bad-viewbox"),
            SvgFault::EmptyViewBox => key!("icon-svg-empty-viewbox"),
            SvgFault::NotSquare => key!("icon-svg-not-square"),
            SvgFault::TokensTooDeep => key!("icon-svg-tokens-too-deep"),
            SvgFault::TokenUnclosed => key!("icon-svg-token-unclosed"),
            SvgFault::TokenWithoutFallback => key!("icon-svg-token-without-fallback"),
            SvgFault::TokenNotDashed => key!("icon-svg-token-not-dashed"),
            SvgFault::UnknownToken { .. } => key!("icon-svg-unknown-token"),
            SvgFault::NeedsManualRepair => key!("icon-svg-needs-manual-repair"),
        }
    }
}

/// A refused SVG: the fault and where in the file it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SvgProblem {
    /// The fault.
    pub fault: SvgFault,
    /// The line, from 1.
    pub line: u32,
    /// The column in characters, from 1.
    pub column: u32,
}

impl SvgProblem {
    /// A problem at a byte offset of `data`; the line and the column are counted from it.
    pub(crate) fn at(data: &[u8], offset: usize, fault: SvgFault) -> SvgProblem {
        let offset = offset.min(data.len());
        let before = &data[..offset];
        let line = before.split(|byte| *byte == b'\n').count();
        let line_start = before.iter().rposition(|byte| *byte == b'\n').map_or(0, |index| index + 1);
        let column = std::str::from_utf8(&data[line_start..offset])
            .map_or(offset - line_start + 1, |text| text.chars().count() + 1);
        SvgProblem { fault, line: qymcad_value::count32(line), column: qymcad_value::count32(column) }
    }
}

impl Said for SvgProblem {
    fn phrase(&self) -> Phrase {
        let phrase =
            Phrase::new(self.fault.key()).with("line", Arg::count(self.line)).with("column", Arg::count(self.column));
        match &self.fault {
            SvgFault::TooBig { limit } => phrase.with("limit", Arg::count(*limit)),
            SvgFault::RootNotSvg { found: name }
            | SvgFault::ForbiddenElement { name }
            | SvgFault::EventHandler { name }
            | SvgFault::EditorAttribute { name }
            | SvgFault::EditorNamespace { name }
            | SvgFault::UnknownToken { token: name } => phrase.with("name", Arg::Text(name.clone())),
            SvgFault::NotUtf8
            | SvgFault::NulByte
            | SvgFault::Script
            | SvgFault::NotXml
            | SvgFault::UnexpectedClose
            | SvgFault::OutsideRoot
            | SvgFault::UndeclaredEntity
            | SvgFault::Doctype
            | SvgFault::ProcessingInstruction
            | SvgFault::MissingRoot
            | SvgFault::UnclosedRoot
            | SvgFault::MultipleRoots
            | SvgFault::RasterImage
            | SvgFault::XmlBase
            | SvgFault::ExternalReference
            | SvgFault::ExternalCss
            | SvgFault::MissingViewBox
            | SvgFault::BadViewBox
            | SvgFault::EmptyViewBox
            | SvgFault::NotSquare
            | SvgFault::TokensTooDeep
            | SvgFault::TokenUnclosed
            | SvgFault::TokenWithoutFallback
            | SvgFault::TokenNotDashed
            | SvgFault::NeedsManualRepair => phrase,
        }
    }

    fn tone(&self) -> Tone {
        Tone::Refusal
    }
}
