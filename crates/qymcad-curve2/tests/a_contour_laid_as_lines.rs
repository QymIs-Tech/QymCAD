//! A CONTOUR LAID AS LINES: generated closed and open runs of lines and arcs bulging up to a half turn, and a whole
//! circle, laid with sags from the finest a curve is laid with (`tol::SAG_MIN`) to 0.5 mm, are straight lines only; every corner of them lies on the curve, every
//! line within the sag of it and every point of the curve within the sag of a line; the contour stays as closed as it
//! was, its area within what the sag cuts off, and every line carries the tag of the edge it lays.

use proptest::prelude::*;
use qymcad_curve2::{Arc2, Bulge, Closure, Contour, Curve, Sweep, TaggedEdge};
use qymcad_math::{Angle, Length, Point2, tol};

/// How far a point said to lie on a curve may stand off it, mm.
const ON: f64 = 1e-7;

/// A run of three to seven pieces, each a line or an arc bulging up to a half turn, closed or open.
fn run() -> impl Strategy<Value = Contour<usize>> {
    let closure = prop_oneof![Just(Closure::Closed), Just(Closure::Open)];
    (prop::collection::vec((4.0..15.0f64, -1.0..1.0f64), 3..8), closure).prop_filter_map(
        "a run that is a contour",
        |(pieces, closure)| {
            let count = u32::try_from(pieces.len()).ok()?;
            let vertices: Vec<Bulge> = pieces
                .iter()
                .zip(0..count)
                .map(|(piece, k)| {
                    let heading = core::f64::consts::TAU * f64::from(k) / f64::from(count);
                    let (length, bulge) = *piece;
                    Bulge { at: Point2 { x: length * heading.cos(), y: length * heading.sin() }, bulge }
                })
                .collect();
            Contour::of_bulges(&vertices, closure).ok()
        },
    )
}

fn contour() -> impl Strategy<Value = Contour<usize>> {
    let circle = (1.0..30.0f64).prop_map(|radius| {
        let curve =
            Curve::Round(Arc2 { centre: Point2 { x: 3.0, y: -2.0 }, radius, start: Angle::ZERO, sweep: Sweep::Whole });
        Contour::new(vec![TaggedEdge { curve, tag: 7 }]).expect("a circle is a contour")
    });
    prop_oneof![4 => run(), 1 => circle]
}

/// How far `p` stands from the nearest line of `lined`.
fn off_lines(lined: &Contour<usize>, p: Point2) -> f64 {
    lined.distance_to(p).unwrap_or(f64::INFINITY)
}

proptest! {
    #[test]
    fn a_contour_laid_as_lines_keeps_within_its_sag_its_closure_and_its_tags(
        contour in contour(),
        sag in tol::SAG_MIN.mm..0.5f64,
    ) {
        let laid = contour.as_lines(Length::mm(sag)).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
        prop_assert_eq!(laid.closure(), contour.closure());
        let reach = sag + ON;
        for line in laid.edges() {
            let Curve::Line(segment) = line.curve else {
                return Err(TestCaseError::fail(format!("a curve not laid: {:?}", line.curve)));
            };
            prop_assert!(contour.edges().iter().any(|edge| edge.tag == line.tag), "a tag of no edge: {}", line.tag);
            for end in [segment.from, segment.to] {
                let off = contour.distance_to(end).unwrap_or(f64::INFINITY);
                prop_assert!(off < ON, "a corner {:?} off the curve by {}", end, off);
            }
            let middle = segment.from.lerp(segment.to, 0.5);
            let off = contour.distance_to(middle).unwrap_or(f64::INFINITY);
            prop_assert!(off <= reach, "a line {:?} strays {} off the curve", segment, off);
        }
        for edge in contour.edges() {
            for k in 0..=32 {
                let p = edge.curve.at(f64::from(k) / 32.0);
                let off = off_lines(&laid, p);
                prop_assert!(off <= reach, "the curve at {:?} stands {} off its lines", p, off);
            }
        }
        if contour.closure() == Closure::Closed {
            let lost = (contour.signed_area() - laid.signed_area()).abs();
            prop_assert!(lost <= sag * contour.length() + ON, "an area of {} lost to a sag of {}", lost, sag);
        }
    }
}
