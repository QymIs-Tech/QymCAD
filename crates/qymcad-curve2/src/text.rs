//! Text outlines from a TrueType or OpenType font, for labels in a sketch. The one job owned here is "the plane
//! outline of a string in a font face"; the font file comes from the caller (the font shelf).
//!
//! Glyph outlines are read through `ttf-parser` and laid exactly ([`label`]): a line as a line, a Bezier piece as the
//! span of a cubic B-spline it is, the loops of each glyph filled by the font's non-zero rule so overlapping strokes
//! are one loop. Font coordinates run Y upwards, as a sketch does.
//!
//! A text keeps its outline traced once for a height of 1 mm at its own origin; [`placed_loop`] writes a loop of it
//! where the text stands, for the sketch's regions and for the rebuild alike.

use qymcad_math::{Angle, Length, Point2, tol};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use ttf_parser::{Face, name_id};

use crate::{Curve, Map2, Segment2};

mod outline;
pub use outline::nonzero_filled;

/// What to write and where.
#[derive(Clone, Copy, Debug)]
pub struct TextSpec<'a> {
    /// The bytes of the font file.
    pub font: &'a [u8],
    /// The face within the file: a `.ttc` collection holds several (a family with its weights, or several families),
    /// and face zero would draw the first of them whatever the person chose.
    pub face: u32,
    /// The text.
    pub text: &'a str,
    /// The height of an em.
    pub height: Length,
    /// Where the baseline of the first character starts.
    pub origin: Point2,
}

/// Why a text was not outlined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextRefusal {
    /// The bytes are not a font, or the face is not in the file.
    FontUnreadable,
    /// The face has no glyph for a character of the text: an icon font chosen by mistake writes nothing.
    MissingGlyph {
        /// The character.
        character: char,
    },
}

impl Said for TextRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            TextRefusal::FontUnreadable => Phrase::new(key!("text-font-unreadable")),
            TextRefusal::MissingGlyph { character } => {
                Phrase::new(key!("text-missing-glyph")).with("character", Arg::Text(character.to_string()))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            TextRefusal::FontUnreadable | TextRefusal::MissingGlyph { .. } => Tone::Refusal,
        }
    }
}

/// Where a text traced for a height of 1 mm at its own origin is written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextPlace {
    /// The height of an em.
    pub height: Length,
    /// The turn of the baseline from the X axis.
    pub turn: Angle,
    /// Where the baseline of the first character starts.
    pub at: Point2,
}

/// The curves of one loop of a text traced for a height of 1 mm at its own origin, written where `place` puts the text:
/// scaled by the height about the origin, turned by the turn, moved to the start of the baseline. A piece that comes
/// out of no length is left out: an outline closes by coming back to its first point, and a segment of zero length
/// makes no wire. A spline whose scaled poles make no spline is left out with it.
#[must_use]
pub fn placed_loop(curves: &[Curve], place: TextPlace) -> Vec<Curve> {
    let map = Map2::turn(Point2::ORIGIN, place.turn).then(Map2::shift(place.at.to_vec()));
    curves
        .iter()
        .filter_map(|c| c.scaled(Point2::ORIGIN, place.height.mm))
        .map(|c| c.mapped(map))
        .filter(|c| c.length() > tol::SAME_POINT.mm)
        .collect()
}

/// What a face calls itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceName {
    /// The family: "Liberation Sans".
    pub family: String,
    /// The style: "Bold".
    pub style: String,
}

/// What a face inside a font file calls itself. The typographic names are preferred over the plain ones: for a face
/// like "Semibold Italic" the plain family carries the style with it, and a list of installed fonts would show one
/// family per weight.
#[must_use]
pub fn face_name(font: &[u8], face: u32) -> Option<FaceName> {
    let face = Face::parse(font, face).ok()?;
    let pick = |want: u16| {
        face.names()
            .into_iter()
            .find(|n| n.name_id == want && n.is_unicode())
            .and_then(|n| n.to_string())
            .filter(|s| !s.trim().is_empty())
    };
    let family = pick(name_id::TYPOGRAPHIC_FAMILY).or_else(|| pick(name_id::FAMILY))?;
    let style =
        pick(name_id::TYPOGRAPHIC_SUBFAMILY).or_else(|| pick(name_id::SUBFAMILY)).unwrap_or_else(|| "Regular".into());
    Some(FaceName { family, style })
}

/// The family name alone: what the bar shows and a label records.
#[must_use]
pub fn family_name(font: &[u8], face: u32) -> Option<String> {
    face_name(font, face).map(|n| n.family)
}

/// How many faces a file holds: a `.ttc` collection several, an ordinary font one.
#[must_use]
pub fn faces_in(font: &[u8]) -> u32 {
    ttf_parser::fonts_in_collection(font).unwrap_or(1)
}

/// Whether the face can write `text`: every character that is not whitespace has a glyph in it (an icon font has
/// thousands of glyphs and not one letter).
///
/// # Errors
///
/// [`TextRefusal::FontUnreadable`] for bytes that are not a font or a face not in the file,
/// [`TextRefusal::MissingGlyph`] for the first character the face cannot draw.
pub fn writes(font: &[u8], face: u32, text: &str) -> Result<(), TextRefusal> {
    let face = Face::parse(font, face).map_err(|_| TextRefusal::FontUnreadable)?;
    if face.units_per_em() == 0 {
        return Err(TextRefusal::FontUnreadable);
    }
    match text.chars().find(|c| !c.is_whitespace() && face.glyph_index(*c).is_none()) {
        Some(character) => Err(TextRefusal::MissingGlyph { character }),
        None => Ok(()),
    }
}

/// One loop of a label: the place of its character in the text, counted in characters (the faces made from it are
/// named by it), and its exact pieces in order - outer loops counter-clockwise, holes clockwise.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelLoop {
    /// The place of the character.
    pub character: usize,
    /// The pieces of the loop: lines and spans of cubic B-splines.
    pub curves: Vec<Curve>,
}

/// THE LOOPS OF A LABEL of `spec`: every glyph laid exactly and filled by the font's non-zero rule, no two loops
/// crossing. Reported behaviour: a variable font's "+" was two bars one over the other, its "1" four strokes, and a
/// cut through them cut some and not others and broke the body; every round letter was laid as straight pieces.
///
/// # Errors
///
/// What [`writes`] refuses: bytes that are not a font, a character the face cannot draw.
pub fn label(spec: &TextSpec<'_>) -> Result<Vec<LabelLoop>, TextRefusal> {
    writes(spec.font, spec.face, spec.text)?;
    Ok(outline::traced(spec))
}

/// The closed loop of straight pieces through `points` (the corners a file of schema 2 kept of a letter), from each to
/// the next and from the last back to the first; a piece of no length is left out.
#[must_use]
pub fn loop_lines(points: &[Point2]) -> Vec<Curve> {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .filter(|(from, to)| from.distance(**to) > 0.0)
        .map(|(from, to)| Curve::Line(Segment2 { from: *from, to: *to }))
        .collect()
}
