//! The door the drawing probes read through, and the curves seen as the edges of a sketch: a line by its ends, an arc
//! by its ends, its centre and the way it runs, a circle by its centre and radius - what the released readers handed
//! the sketch.

use qymcad_curve2::{Arc2, Curve, Segment2, Sweep};
use qymcad_io::{DrawingCurves, EntityName, FormatId, LeftOutCount, LeftOutWhy, ReadLimits};
use qymcad_math::Point2;
use qymcad_phrase::Phrase;

/// The drawing of `format` holding `bytes`, read as an import reads it: the curves, or the released words of its
/// refusal ([`qymcad_io::FileRefusal::released_read_words`]), the words the session says it in.
pub(crate) fn read(format: FormatId, bytes: &[u8]) -> Result<DrawingCurves, Phrase> {
    qymcad_io::read_drawing(bytes, format, &ReadLimits::STANDARD).map_err(|refusal| refusal.released_read_words(format))
}

/// A file of `tests/data/drawing`, read as an import reads it.
pub(crate) fn data(format: FormatId, name: &str) -> DrawingCurves {
    let path = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/drawing")).join(name);
    let bytes = std::fs::read(path).expect("the drawing is there");
    read(format, &bytes).expect("the drawing reads")
}

/// `count` entities of the kind `name` that did not come in for `why`.
pub(crate) fn left(name: &str, count: u64, why: LeftOutWhy) -> LeftOutCount {
    LeftOutCount { what: EntityName::Named { name: name.to_owned() }, count, why }
}

/// `count` IGES entities of the type `number` that did not come in for `why`.
pub(crate) fn left_type(number: u32, count: u64, why: LeftOutWhy) -> LeftOutCount {
    LeftOutCount { what: EntityName::IgesType { number }, count, why }
}

/// What did not come in for `why`, in the order of the kinds.
pub(crate) fn left_for(d: &DrawingCurves, why: LeftOutWhy) -> Vec<LeftOutCount> {
    d.left_out.iter().filter(|l| l.why == why).cloned().collect()
}

/// An arc as the sketch takes it: its two ends, its centre, and whether it runs counter-clockwise.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ArcEdge {
    pub(crate) a: Point2,
    pub(crate) b: Point2,
    pub(crate) centre: Point2,
    pub(crate) ccw: bool,
}

/// The arc of a curve that is a part of a circle.
pub(crate) fn arc(c: &Curve) -> Option<ArcEdge> {
    let Curve::Round(Arc2 { centre, sweep: Sweep::Part(s), .. }) = c else { return None };
    let ends = c.ends()?;
    Some(ArcEdge { a: ends.start, b: ends.end, centre: *centre, ccw: s.to_radians() > 0.0 })
}

/// The circle of a curve that is a whole one.
pub(crate) fn circle(c: &Curve) -> Option<Arc2> {
    match c {
        Curve::Round(a) if a.sweep == Sweep::Whole => Some(*a),
        Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => None,
    }
}

/// The segment of a curve that is a line.
pub(crate) fn line(c: &Curve) -> Option<Segment2> {
    match c {
        Curve::Line(s) => Some(*s),
        Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => None,
    }
}

/// The point of a curve at the share `u` of its run, 0 its start, 1 its end.
pub(crate) fn at(c: &Curve, u: f64) -> Point2 {
    let range = c.range();
    c.at(range.from + (range.to - range.from) * u)
}

/// Whether `p` stands within 1e-9 of the point whose X and Y are `want`.
pub(crate) fn near(p: Point2, want: [f64; 2]) -> bool {
    (p.x - want[0]).abs() < 1e-9 && (p.y - want[1]).abs() < 1e-9
}

/// The lines of a drawing, each by its two ends as four numbers rounded to 1e-9, so that a turn's -0 and 6e-17 read
/// as 0.
pub(crate) fn lines(curves: &[Curve]) -> Vec<[f64; 4]> {
    let round = |v: f64| (v * 1e9).round() / 1e9 + 0.0;
    curves.iter().filter_map(line).map(|s| [s.from.x, s.from.y, s.to.x, s.to.y].map(round)).collect()
}

/// The lines of a drawing ordered by their start.
pub(crate) fn sorted_lines(curves: &[Curve]) -> Vec<[f64; 4]> {
    let mut got = lines(curves);
    got.sort_by(|a, b| {
        a.iter().zip(b).map(|(p, q)| p.total_cmp(q)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
    });
    got
}

/// Whether every number of every curve is finite.
pub(crate) fn all_finite(curves: &[Curve]) -> bool {
    curves.iter().all(|c| c.is_finite() && (0..=8).all(|k| at(c, f64::from(k) / 8.0).is_finite()))
}

/// Whether every end of `curves` meets exactly one other end: the curves make closed contours.
pub(crate) fn closed(curves: &[Curve]) -> bool {
    let ends: Vec<Point2> = curves.iter().filter_map(Curve::ends).flat_map(|e| [e.start, e.end]).collect();
    ends.iter().all(|p| ends.iter().filter(|q| q.distance(*p) < 1e-9).count() == 2)
}
