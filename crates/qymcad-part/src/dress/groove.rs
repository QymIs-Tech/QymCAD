//! What the groove of a thread takes off its stock, as the thread's contract states it: the volume a profile swept
//! along a helix removes, worked out by Pappus - the area of the profile on the material's side of the stock's surface,
//! swept round the axis at the radius of its centroid, once per pitch along the length. The one job owned here: the
//! numbers the thread's contract compares the kernel's body with.
//!
//! An ISO metric groove, outside or inside, is worked out from the standard's own figures (ISO 68-1), independently of
//! the profile the program cuts; the groove of any other standard, or of a rounding typed in place of the standard's,
//! from the axial profile the program lays ([`ThreadSpec::geometry`]), cut at the surface of the stock by the curves'
//! own boolean, its area and centroid the contour's own.

use std::f64::consts::PI;

use qymcad_curve2::boolean2::{self, Op, Operands};
use qymcad_curve2::thread::{ThreadSide, ThreadSpec};
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_math::{Box2, Point2};

/// The steps the radius of an ISO groove is cut into when its width is summed radius by radius: 4000 steps over the
/// depth of a groove of a pitch of 2.5, 0.38 um each, put the sum within 1e-6 of the integral.
const STEPS: u32 = 4000;

/// What a groove swept round per pitch takes, summed radius by radius: `width(r)` is the width along the axis the
/// groove takes at radius r within one pitch, summed from `from` to `to`, swept round and laid along `length`.
fn swept(width: impl Fn(f64) -> f64, run: Run) -> f64 {
    let step = (run.to - run.from) / f64::from(STEPS);
    let per_pitch: f64 = (0..STEPS)
        .map(|i| run.from + (f64::from(i) + 0.5) * step)
        .map(|r| width(r).max(0.0) * 2.0 * PI * r * step)
        .sum();
    per_pitch * run.length / run.pitch
}

/// A groove's run: between which radii it is summed, at what pitch, over what length.
#[derive(Clone, Copy, Debug)]
struct Run {
    from: f64,
    to: f64,
    pitch: f64,
    length: f64,
}

/// A thread of the standard's own figures: its nominal diameter, its pitch and the length it is cut over.
#[derive(Clone, Copy, Debug)]
pub(super) struct Iso {
    /// The nominal (major) diameter, mm.
    pub(super) nominal: f64,
    /// The pitch, mm.
    pub(super) pitch: f64,
    /// The length cut, mm.
    pub(super) length: f64,
}

/// The groove of an outer ISO metric thread: flanks at 30 deg off the radius from the crest flat of p / 8 at the major
/// diameter, down to a root rounded at H / 6 at the diameter d - 1.226869 p.
pub(super) fn outer_iso(thread: Iso) -> f64 {
    let Iso { nominal: d, pitch: p, length } = thread;
    let h = p * 3f64.sqrt() / 2.0;
    let t30 = (PI / 6.0).tan();
    let root = d / 2.0 - 0.613_434 * p;
    let round = h / 6.0;
    let centre = root + round;
    let tangent = centre - round / 2.0;
    let width = |r: f64| {
        if r >= tangent {
            2.0 * ((p / 2.0 - p / 16.0) - (d / 2.0 - r) * t30)
        } else {
            2.0 * (round * round - (centre - r).powi(2)).max(0.0).sqrt()
        }
    };
    swept(width, Run { from: root, to: d / 2.0, pitch: p, length })
}

/// The groove of an inner ISO metric thread in a hole drilled `hole` across: the room the bolt's tooth takes, 3/4 of
/// the pitch wide at the basic minor diameter d - 1.082532 p, narrowing to the flat of p / 8 at the major diameter,
/// from the wall of the hole out.
pub(super) fn inner_iso(thread: Iso, hole: f64) -> f64 {
    let Iso { nominal: d, pitch: p, length } = thread;
    let minor = d - 1.082_532 * p;
    let width = |r: f64| p * (0.75 - 0.625 * (r - minor / 2.0) / ((d - minor) / 2.0));
    swept(width, Run { from: hole / 2.0, to: d / 2.0, pitch: p, length })
}

/// The groove of a thread as the program lays its profile, cut over `length`: the closed profile
/// ([`ThreadSpec::geometry`]) met with a band of the material on its side of the stock's surface (below it on a shaft,
/// beyond it in the wall of a hole) by the plane boolean of curves ([`boolean2::apply`]), each piece's area swept round
/// at the radius of its centroid once per pitch. `None` when the profile is no closed contour.
pub(super) fn of_profile(spec: &ThreadSpec, length: f64) -> Option<f64> {
    let geometry = spec.geometry();
    let edges = geometry.groove.iter().map(|curve| TaggedEdge { curve: curve.clone(), tag: () }).collect();
    let groove = Contour::new(edges).ok()?;
    let Box2::Spanned(span) = groove.bounds() else { return None };
    let across = Across { from: span.min.x - MARGIN, to: span.max.x + MARGIN };
    let (surface, material) = match spec.side {
        ThreadSide::External => (geometry.major.mm / 2.0, Across { from: span.min.y - MARGIN, to: 0.0 }),
        ThreadSide::Internal => (geometry.stock.mm / 2.0, Across { from: 0.0, to: span.max.y + MARGIN }),
    };
    let stock = band(Band { along: across, radial: material })?;
    let pieces = boolean2::apply(Operands { first: &[groove], second: &[stock] }, Op::Intersect);
    let per_pitch: f64 = pieces
        .iter()
        .filter_map(|piece| piece.centroid().map(|centre| 2.0 * PI * (surface + centre.y) * piece.signed_area()))
        .sum();
    Some(per_pitch.abs() * length / geometry.pitch.mm)
}

/// How far the band of the material reaches past the groove's box on every side, mm: any length clear of the profile
/// keeps the band's edges off it, so the boolean meets the profile at the stock's surface alone.
const MARGIN: f64 = 1.0;

/// A run along one axis of a profile, from the lower number to the higher.
#[derive(Clone, Copy, Debug)]
struct Across {
    from: f64,
    to: f64,
}

/// A rectangle of the plane of a groove: its span along the axis and its span out from it.
#[derive(Clone, Copy, Debug)]
struct Band {
    along: Across,
    radial: Across,
}

/// The rectangle `along` the axis by `radial` out, counter-clockwise.
fn band(rectangle: Band) -> Option<Contour<()>> {
    let Band { along, radial } = rectangle;
    let start = Point2 { x: along.from, y: radial.from };
    let round = [
        start,
        Point2 { x: along.to, y: radial.from },
        Point2 { x: along.to, y: radial.to },
        Point2 { x: along.from, y: radial.to },
        start,
    ];
    let edges = round
        .windows(2)
        .filter_map(|side| match side {
            [from, to] => Some(TaggedEdge { curve: Curve::Line(Segment2 { from: *from, to: *to }), tag: () }),
            _ => None,
        })
        .collect();
    Contour::new(edges).ok()
}
