//! AN SVG COMES IN AS THE CURVES IT DRAWS, IN MILLIMETRES: a rectangle as its four lines, a circle as the four cubic
//! Beziers the SVG library makes of it - splines, not runs of segments - closing on themselves round the circle's area,
//! a corner between two curves of a path two splines meeting there; a sheet in millimetres puts a user unit to a
//! millimetre, a sheet with no unit is in CSS pixels of 1/96 inch.
//!
//! Reported behaviour: a 40 x 30 rectangle on a sheet in millimetres came in 151.18 x 113.39, every length 96/25.4
//! times too long; a curve of an SVG came in as 12 or 16 segments a Bezier.
//!
//! The released probes laid the curves into a sketch, which joined the four smooth Beziers of a circle into one spline
//! of four nodes; that join belongs to the sketch, so here the four splines are checked to meet end to end with one
//! tangent, what the join needs.

use qymcad_curve2::Curve;
use qymcad_io::{FileUnit, FileUnitSeen, FormatId, ReadLimits, read_drawing};
use qymcad_math::{Length, Point2};

use crate::drawing::at;

/// The sag the curves are laid with to measure their areas.
const SAG: Length = Length::mm(1e-4);

/// How close two ends are to be one point: usvg hands its points over as 32-bit floats, 1e-5 of 100 mm.
const SAME_END: f64 = 1e-3;

/// The curves of the SVG `text`, read as an import reads it.
fn curves(text: &str) -> Vec<Curve> {
    let read = read_drawing(text.as_bytes(), FormatId::Svg, &ReadLimits::STANDARD).expect("the SVG is read");
    assert_eq!(read.unit, FileUnitSeen::Stated(FileUnit::Millimetre), "the SVG reader hands over millimetres");
    assert!(read.left_out.is_empty(), "left out {:?}", read.left_out);
    read.curves
}

/// The area of a closed run of points, mm^2, either way round.
fn shoelace(points: &[Point2]) -> f64 {
    let twice: f64 = points.windows(2).map(|w| w[0].x * w[1].y - w[1].x * w[0].y).sum();
    (twice / 2.0).abs()
}

/// The areas of the closed regions the curves make, each region the curves that follow on end to end.
fn areas(curves: &[Curve]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut run: Vec<Point2> = Vec::new();
    let mut close = |run: &mut Vec<Point2>| {
        if let (Some(first), Some(last)) = (run.first(), run.last())
            && first.distance(*last) < SAME_END
        {
            out.push(shoelace(run));
        }
        run.clear();
    };
    for c in curves {
        let laid = c.polyline(SAG);
        if let (Some(last), Some(start)) = (run.last(), laid.first())
            && last.distance(*start) >= SAME_END
        {
            close(&mut run);
        }
        run.extend(laid);
    }
    close(&mut run);
    out
}

/// How many curves are lines and how many splines.
struct Kinds {
    lines: usize,
    splines: usize,
}

fn kinds(curves: &[Curve]) -> Kinds {
    Kinds {
        lines: curves.iter().filter(|c| matches!(c, Curve::Line(_))).count(),
        splines: curves.iter().filter(|c| matches!(c, Curve::Spline(_))).count(),
    }
}

/// The area of the circle of radius 15 the first sheet draws, mm^2.
const CIRCLE: f64 = std::f64::consts::PI * 225.0;

/// An SVG to read and the areas it must make, mm^2, each within `within`.
struct Sheet {
    why: &'static str,
    svg: &'static str,
    areas: &'static [f64],
    within: f64,
}

#[test]
fn every_shape_of_an_svg_comes_in_at_its_size_in_millimetres() {
    let rows = [
        Sheet {
            why: "a rectangle and a circle on a sheet of 100 x 80 mm",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="80mm" viewBox="0 0 100 80"><rect x="10" y="10" width="40" height="30"/><circle cx="70" cy="40" r="15"/></svg>"#,
            areas: &[1200.0, CIRCLE],
            within: 0.5,
        },
        Sheet {
            why: "a 40 x 30 rectangle on a sheet in millimetres",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" width="42mm" height="32mm" viewBox="0 0 42 32"><rect x="1" y="1" width="40" height="30" fill="none" stroke="black"/></svg>"#,
            areas: &[1200.0],
            within: 1.0,
        },
        Sheet {
            why: "a 96 x 96 square on a sheet with no unit (CSS pixels)",
            svg: r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><rect x="10" y="10" width="96" height="96" fill="none" stroke="black"/></svg>"#,
            areas: &[25.4 * 25.4],
            within: 1.0,
        },
    ];
    let mut failures = Vec::new();
    for Sheet { why, svg, areas: want, within } in rows {
        let got = areas(&curves(svg));
        let found = got.len() == want.len() && want.iter().all(|w| got.iter().any(|g| (g - w).abs() < within));
        if !found {
            failures.push(format!("{why}: regions of {got:?} mm^2, not {want:?}"));
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_circle_of_an_svg_comes_in_as_four_splines_closing_smoothly_round_its_area() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100"><circle cx="50" cy="50" r="15" fill="none" stroke="black"/></svg>"#;
    let got = curves(svg);
    let Kinds { lines, splines } = kinds(&got);
    assert!(lines == 0 && splines == 4 && got.len() == 4, "a circle came in as {lines} lines and {splines} splines");
    let want = std::f64::consts::PI * 225.0;
    let regions = areas(&got);
    assert!(regions.len() == 1 && (regions[0] - want).abs() < 0.5, "regions of {regions:?} mm^2, not {want:.1}");
    // each spline leaves where the one before it ends, in the way it arrives: no corner for a sketch to keep
    for k in 0..got.len() {
        let (before, after) = (&got[k], &got[(k + 1) % got.len()]);
        let (Some(end), Some(start)) = (before.ends(), after.ends()) else { panic!("a spline without ends") };
        assert!(
            end.end.distance(start.start) < SAME_END,
            "spline {k} ends at {:?}, the next starts at {:?}",
            end.end,
            start.start
        );
        let arrive = end.end - at(before, 0.999);
        let leave = at(after, 0.001) - start.start;
        let turn = arrive.cross(leave) / (arrive.length() * leave.length());
        assert!(turn.abs() < 1e-2, "spline {k} meets the next at a corner: sine {turn}");
    }
}

#[test]
fn a_corner_between_two_curves_of_an_svg_stays_a_corner() {
    // two arches meeting at (40, 50) at a corner, closed by a line along the bottom
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100"><path d="M 0 50 C 0 20 40 20 40 50 C 40 20 80 20 80 50 Z" fill="none" stroke="black"/></svg>"#;
    let got = curves(svg);
    let Kinds { lines, splines } = kinds(&got);
    assert!(lines == 1 && splines == 2, "two arches came in as {lines} lines and {splines} splines");
    let (Some(first), Some(second)) = (got[0].ends(), got[1].ends()) else { panic!("the arches have no ends") };
    let corner = Point2 { x: 40.0, y: 50.0 };
    assert!(
        first.end.distance(corner) < SAME_END && second.start.distance(corner) < SAME_END,
        "the arches meet at {:?} and {:?}, not at {corner:?}",
        first.end,
        second.start
    );
}
