//! Every drawing row of the format table round trips generated drawings, not one fixture: lines, arcs and ellipses
//! whole and in part turning either way from any start, ellipses whose minor axis lies either side of the major, and
//! Bezier splines, anywhere on the sheet. DXF keeps every curve as the kind it is, where it stands; SVG keeps the
//! geometry on a sheet of its own, its arcs coming back as the Beziers of its library.

use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use qymcad_curve2::{Arc2, BSpline, CubicBezier, Curve, EllipseArc2, Segment2, Sweep};
use qymcad_io::{FORMATS, FormatId, Lands, ReadLimits, Writes, read_drawing, write_drawing};
use qymcad_math::{Angle, Point2, Vec2};

use crate::generate::{cases, run_generated};

fn point() -> impl Strategy<Value = Point2> {
    (-200.0f64..200.0, -200.0f64..200.0).prop_map(|(x, y)| Point2 { x, y })
}

/// A sweep: whole, or a part of either sign between 10 and 350 deg.
fn sweep() -> impl Strategy<Value = Sweep> {
    prop_oneof![
        1 => Just(Sweep::Whole),
        4 => (10.0f64..350.0, prop_oneof![Just(1.0), Just(-1.0)])
            .prop_map(|(deg, sign)| Sweep::Part(Angle::degrees(sign * deg))),
    ]
}

/// Which side of the major axis the minor lies.
#[derive(Clone, Copy, Debug)]
enum MinorSide {
    Left,
    Right,
}

fn line() -> impl Strategy<Value = Curve> {
    (point(), point())
        .prop_filter("a line of some length", |(a, b)| a.distance(*b) > 0.1)
        .prop_map(|(from, to)| Curve::Line(Segment2 { from, to }))
}

fn curve() -> impl Strategy<Value = Curve> {
    let start = (-180.0f64..180.0).prop_map(Angle::degrees);
    let round = (point(), 0.5f64..50.0, start.clone(), sweep())
        .prop_map(|(centre, radius, start, sweep)| Curve::Round(Arc2 { centre, radius, start, sweep }));
    let side = prop_oneof![Just(MinorSide::Left), Just(MinorSide::Right)];
    let oval = (point(), 1.0f64..50.0, 0.2f64..0.95, -180.0f64..180.0, side, start, sweep()).prop_map(
        |(centre, long, ratio, tilt, side, start, sweep)| {
            let (sin, cos) = tilt.to_radians().sin_cos();
            let major = Vec2 { x: long * cos, y: long * sin };
            let left = Vec2 { x: -major.y * ratio, y: major.x * ratio };
            let minor = match side {
                MinorSide::Left => left,
                MinorSide::Right => left * -1.0,
            };
            Curve::Oval(EllipseArc2 { centre, major, minor, start, sweep })
        },
    );
    let spline = (point(), point(), point(), point())
        .prop_filter("a spline of some length", |(a, _, _, d)| a.distance(*d) > 0.1)
        .prop_map(|(start, start_pull, end_pull, end)| {
            Curve::Spline(BSpline::bezier(CubicBezier { start, start_pull, end_pull, end }))
        });
    prop_oneof![line(), round, oval, spline]
}

/// The largest radius or semi-axis of a drawing: what an arc laid as Beziers strays by is a share of it.
fn largest_radius(curves: &[Curve]) -> f64 {
    curves
        .iter()
        .map(|c| match c {
            Curve::Round(a) => a.radius,
            Curve::Oval(e) => e.major.length(),
            Curve::Line(_) | Curve::Spline(_) => 0.0,
        })
        .fold(0.0, f64::max)
}

#[test]
fn every_drawing_row_round_trips_generated_drawings() {
    let rows: Vec<_> =
        FORMATS.iter().filter(|f| f.reads == Some(Lands::Drawing) && f.writes == Some(Writes::Drawing)).collect();
    assert!(rows.len() >= 2, "the drawing rows of the table: {}", rows.len());
    // a line first: its start is a point both sides hold exactly, which places the sheet of SVG on the sketch
    let drawing = (line(), proptest::collection::vec(curve(), 0..7)).prop_map(|(first, rest)| {
        let mut curves = vec![first];
        curves.extend(rest);
        curves
    });
    run_generated("a generated drawing", &drawing, cases(32), |curves| {
        let mut failures = Vec::new();
        for format in &rows {
            let id = format.id;
            let bytes = write_drawing(&curves, id).map_err(|r| TestCaseError::fail(format!("{id:?}: {r:?}")))?;
            let read = read_drawing(&bytes, id, &ReadLimits::STANDARD)
                .map_err(|r| TestCaseError::fail(format!("{id:?}: what the writer wrote is refused: {r:?}")))?;
            // DXF writes 12 digits after the point; SVG writes 6 and its library lays a quarter turn of an arc as a
            // cubic Bezier straying 2.7e-4 of the radius, in single precision on a sheet of up to 500 mm (1.1 um
            // measured on a slim ellipse of 1.2 mm)
            let (align, tolerance) = if id == FormatId::Dxf {
                (Align::AsWritten, 1e-6)
            } else {
                (Align::FirstStart, 3e-4 * largest_radius(&curves) + 2e-3)
            };
            let off = Drawings { written: &curves, read: &read.curves }.apart(align);
            if off > tolerance {
                failures.push(format!("{id:?}: the curves read stand {off} mm from the curves written"));
            }
            if id == FormatId::Dxf {
                let kind = |c: &Curve| std::mem::discriminant(c);
                if curves.iter().map(kind).collect::<Vec<_>>() != read.curves.iter().map(kind).collect::<Vec<_>>() {
                    failures.push(format!("{id:?}: the kinds of the curves changed: {:?}", read.curves));
                }
            }
            if !read.left_out.is_empty() {
                failures.push(format!("{id:?}: left out {:?}", read.left_out));
            }
        }
        if failures.is_empty() { Ok(()) } else { Err(TestCaseError::fail(failures.join("\n"))) }
    });
}

/// Whether drawings are compared where they stand, or moved so the starts of their first curves meet (SVG writes a
/// sheet of its own).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Align {
    AsWritten,
    FirstStart,
}

/// How many even places of each curve the comparison looks at.
const LOOKS: u32 = 64;

/// The even places of every curve of a drawing.
fn places(curves: &[Curve]) -> Vec<Point2> {
    curves
        .iter()
        .flat_map(|c| {
            let range = c.range();
            (0..=LOOKS).map(move |k| c.at(range.from + (range.to - range.from) * f64::from(k) / f64::from(LOOKS)))
        })
        .collect()
}

/// The start of the first curve of a drawing.
fn first_start(curves: &[Curve]) -> Point2 {
    curves.first().map_or(Point2::ORIGIN, |c| c.at(c.range().from))
}

/// A drawing written and the drawing read back.
#[derive(Clone, Copy)]
struct Drawings<'a> {
    written: &'a [Curve],
    read: &'a [Curve],
}

impl Drawings<'_> {
    /// The farthest an even place of one drawing stands from the other drawing's curves, either way: each distance to
    /// the nearest point of a curve (exact for lines and arcs, polished for ellipses and splines), so the measure is
    /// the format's and not the coarseness of a laying.
    fn apart(&self, align: Align) -> f64 {
        let Drawings { written, read } = *self;
        let ours = places(written);
        let theirs = places(read);
        let shift = if align == Align::FirstStart { first_start(read) - first_start(written) } else { Vec2::ZERO };
        let one_way = |points: &[Point2], by: Vec2, curves: &[Curve]| {
            points
                .iter()
                .map(|q| {
                    let q = *q + by;
                    curves.iter().map(|c| c.nearest(q).point.distance(q)).fold(f64::INFINITY, f64::min)
                })
                .fold(0.0, f64::max)
        };
        one_way(&ours, shift, read).max(one_way(&theirs, shift * -1.0, written))
    }
}
