//! The outlines of a text, with the font the program carries: "AB" is at least three closed loops (an outer one and a
//! hole of A, an outer one and two holes of B), each a closed loop; the height asked is the height of the
//! glyphs, doubled when it is doubled; an origin moves the whole label by exactly itself; a space moves the pen on; a
//! character the font has no glyph for is refused in words; an empty, a broken or a cut-off font, and an
//! empty string, write nothing and never panic; the face asked of a file is the face written.
//!
//! The released probes looked for a font of the machine and passed over when none was found; these write with the font
//! the program carries, which is always there.

use qymcad_curve2::text::{TextSpec, faces_in, label};
use qymcad_curve2::{Closure, Contour, TaggedEdge};
use qymcad_math::{Box2, Length, Point2, Span2};

#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::corners;

#[path = "common/font.rs"]
mod font;
use font::font;

/// How a text is asked of a font.
struct Asked<'a> {
    font: &'a [u8],
    face: u32,
    text: &'a str,
    height: f64,
    origin: Point2,
}

/// The ends of every piece of every loop of the text asked.
fn written(asked: &Asked<'_>) -> Vec<Point2> {
    let spec = TextSpec {
        font: asked.font,
        face: asked.face,
        text: asked.text,
        height: Length::mm(asked.height),
        origin: asked.origin,
    };
    // a text the font cannot write writes nothing
    label(&spec)
        .unwrap_or_default()
        .into_iter()
        .flat_map(|lp| lp.curves)
        .filter_map(|curve| curve.ends())
        .flat_map(|ends| [ends.start, ends.end])
        .collect()
}

/// The box of points: lowest and highest along each axis.
fn extent(points: &[Point2]) -> Span2 {
    corners(Box2::of_points(points.iter().copied()))
}

#[test]
fn text_makes_closed_glyph_loops() {
    let font = font();
    let spec = TextSpec { font: &font, face: 0, text: "AB", height: Length::mm(10.0), origin: Point2::ORIGIN };
    let loops = label(&spec).expect("the font writes AB");
    assert!(loops.len() >= 3, "A and B make at least three loops, not {}", loops.len());
    for lp in &loops {
        assert!(lp.curves.len() >= 3, "a loop of {} pieces", lp.curves.len());
        let edges = lp.curves.iter().map(|c| TaggedEdge { curve: c.clone(), tag: () }).collect();
        let contour = Contour::new(edges).expect("a glyph loop is a chain");
        assert_eq!(contour.closure(), Closure::Closed, "a glyph loop is closed");
    }
}

#[test]
fn text_height_and_origin_are_honest() {
    let font = font();
    let at = |height: f64, origin: Point2| written(&Asked { font: &font, face: 0, text: "H", height, origin });
    let small = extent(&at(10.0, Point2::ORIGIN));
    let large = extent(&at(20.0, Point2::ORIGIN));
    let ratio = (large.max.y - large.min.y) / (small.max.y - small.min.y);
    assert!((ratio - 2.0).abs() < 0.02, "doubling the height doubles the glyph: {ratio}");
    let moved = extent(&at(10.0, Point2 { x: 7.0, y: -3.0 }));
    let shift = Point2 { x: moved.min.x - small.min.x, y: moved.min.y - small.min.y };
    let exact = (shift.x - 7.0).abs() < 1e-9 && (shift.y + 3.0).abs() < 1e-9;
    assert!(exact, "the label is moved by {shift:?}, not (7, -3)");
}

#[test]
fn spaces_advance_and_a_character_with_no_glyph_is_refused() {
    let font = font();
    let right = |text: &str| {
        extent(&written(&Asked { font: &font, face: 0, text, height: 10.0, origin: Point2::ORIGIN })).max.x
    };
    let close = right("AA");
    let apart = right("A A");
    assert!(apart > close + 1.0, "the space moves the pen on: {apart} against {close}");
    // a character with no glyph is refused in words, the character named, and nothing is written
    let spec = TextSpec { font: &font, face: 0, text: "A\u{1F642}A", height: Length::mm(10.0), origin: Point2::ORIGIN };
    assert_eq!(
        label(&spec),
        Err(qymcad_curve2::text::TextRefusal::MissingGlyph { character: '\u{1F642}' }),
        "a character the font has no glyph for is refused"
    );
}

#[test]
fn broken_font_returns_empty_without_panic() {
    let nothing = |font: &[u8], text: &str| {
        written(&Asked { font, face: 0, text, height: 10.0, origin: Point2::ORIGIN }).is_empty()
    };
    assert!(nothing(&[], "ABC"), "an empty font writes something");
    assert!(nothing(b"not a font at all", "ABC"), "rubbish in place of a font writes something");
    let font = font();
    let third = font.len() / 3;
    let _ = written(&Asked { font: &font[..third], face: 0, text: "ABC", height: 10.0, origin: Point2::ORIGIN });
    assert!(nothing(&font, ""), "an empty string writes something");
}

#[test]
fn the_face_index_reaches_the_parser() {
    let font = font();
    assert_eq!(faces_in(&font), 1, "GUARD: this file is not a collection");
    let face = |face: u32| written(&Asked { font: &font, face, text: "H", height: 10.0, origin: Point2::ORIGIN });
    assert!(!face(0).is_empty(), "the only face of the file writes nothing");
    assert!(face(1).is_empty(), "a face the file does not hold wrote something: the index is ignored");
}

/// A LOOP OF A GLYPH SAVED WITH ITS SEAM POINT REPEATED IS THE SAME LOOP: the corners of a letter as a file of schema 2
/// held them, the first repeated at the end, make the same straight pieces as without the repeat, and one closed region
/// of the same area - the converter of old files reads every saved text through this door.
#[test]
fn a_loop_saved_with_its_seam_point_repeated_is_the_same_loop() {
    use qymcad_curve2::arrange::{TaggedCurve, regions};
    let corners = vec![
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 4.0, y: 0.0 },
        Point2 { x: 4.0, y: 7.0 },
        Point2 { x: 2.0, y: 9.0 },
        Point2 { x: 0.0, y: 7.0 },
    ];
    let mut repeated = corners.clone();
    repeated.extend(corners.first().copied());
    let plain = qymcad_curve2::text::loop_lines(&corners);
    let saved = qymcad_curve2::text::loop_lines(&repeated);
    assert_eq!(saved, plain, "the repeated seam point left a piece of its own");
    let tagged: Vec<TaggedCurve<usize>> =
        saved.into_iter().enumerate().map(|(tag, curve)| TaggedCurve { curve, tag }).collect();
    let found = regions(&tagged, qymcad_math::tol::SKETCH_WELD);
    let areas: Vec<f64> = found.list.iter().map(|r| r.outer.signed_area()).collect();
    assert!(
        areas.len() == 1 && (areas[0] - 32.0).abs() < 1e-9,
        "the loop saved encloses {areas:?}, not one region of 32"
    );
}
