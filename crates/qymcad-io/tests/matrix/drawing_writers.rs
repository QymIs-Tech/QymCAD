//! AN ELLIPSE AND A SPLINE GO OUT AND COME BACK AS THEMSELVES: written to DXF they are an ELLIPSE and a SPLINE of the
//! file, not runs of LINEs, and read back they are the curves they were, to 0.01 mm. Written to SVG an ellipse is an
//! elliptical arc of a path, a line a `<line>`, a circle a `<circle>`, an arc a `<path>`.
//!
//! Reported behaviour: DXF wrote an ellipse and a spline as 48 LINEs each and read them back as segments, and SVG wrote
//! an ellipse as a polyline.
//!
//! The third released probe of the file, `::a_dxf_ellipse_and_spline_laid_into_a_sketch_are_an_ellipse_and_one_spline`,
//! lays the curves into a sketch: that is the sketch's import, not this crate's; here the spline read back is checked
//! to be one spline.

use qymcad_curve2::{Arc2, BSpline, Closure, Curve, EllipseArc2, Segment2, SplineThrough, Sweep};
use qymcad_io::{FileUnit, FileUnitSeen, FormatId, ReadLimits, read_drawing, write_drawing};
use qymcad_math::{Angle, Length, Point2, Vec2};

/// The sag the curves are laid with to be compared.
const SAG: Length = Length::mm(1e-4);

/// A whole ellipse 12 by 5 turned by 30 deg, an arc of an ellipse whose minor axis is the longer and runs a quarter
/// clockwise of the major and whose way is clockwise, and a spline through three nodes.
fn curves() -> Vec<Curve> {
    let t = 30f64.to_radians();
    let through = SplineThrough {
        nodes: vec![Point2 { x: 0.0, y: 30.0 }, Point2 { x: 12.0, y: 30.0 }, Point2 { x: 24.0, y: 33.0 }],
        handles: Vec::new(),
        closure: Closure::Open,
    };
    vec![
        Curve::Oval(EllipseArc2 {
            centre: Point2 { x: 10.0, y: 5.0 },
            major: Vec2::at_heading(Angle::radians(t)) * 12.0,
            minor: Vec2 { x: -5.0 * t.sin(), y: 5.0 * t.cos() },
            start: Angle::ZERO,
            sweep: Sweep::Whole,
        }),
        Curve::Oval(EllipseArc2 {
            centre: Point2 { x: 40.0, y: 0.0 },
            major: Vec2 { x: 3.0, y: 0.0 },
            minor: Vec2 { x: 0.0, y: -7.0 },
            start: Angle::radians(0.4),
            sweep: Sweep::Part(Angle::radians(-2.0)),
        }),
        Curve::Spline(BSpline::through(&through).expect("a spline through three nodes")),
    ]
}

/// The curve `want` and the curve read back for it.
struct Pair<'c> {
    want: &'c Curve,
    got: &'c Curve,
}

/// How far the two curves of a pair stray from each other at most, each laid as a polyline and every corner of one
/// looked up on the other.
fn apart(pair: &Pair<'_>) -> f64 {
    let one_way = |a: &Curve, b: &Curve| {
        let along = b.polyline(SAG);
        let segments: Vec<Segment2> = along.windows(2).map(|w| Segment2 { from: w[0], to: w[1] }).collect();
        a.polyline(SAG)
            .iter()
            .map(|q| segments.iter().map(|s| s.distance(*q)).fold(f64::INFINITY, f64::min))
            .fold(0.0, f64::max)
    };
    one_way(pair.want, pair.got).max(one_way(pair.got, pair.want))
}

/// How many entities of each name a DXF text holds.
fn entities(text: &str) -> std::collections::BTreeMap<&str, usize> {
    let lines: Vec<&str> = text.lines().collect();
    let mut counted = std::collections::BTreeMap::new();
    for pair in lines.windows(2).filter(|w| w[0].trim() == "0") {
        *counted.entry(pair[1].trim()).or_insert(0) += 1;
    }
    counted
}

#[test]
fn an_ellipse_and_a_spline_written_to_dxf_come_back_as_themselves() {
    let written = curves();
    let bytes = write_drawing(&written, FormatId::Dxf).expect("the DXF is written");
    let text = String::from_utf8(bytes.clone()).expect("a DXF of text");
    let mut failures = Vec::new();
    let named = entities(&text);
    let counted = ["ELLIPSE", "SPLINE", "LINE"].map(|name| named.get(name).copied().unwrap_or(0));
    if counted != [2, 1, 0] {
        failures.push(format!("the file holds {counted:?} ELLIPSE, SPLINE and LINE, not [2, 1, 0]"));
    }
    let back = read_drawing(&bytes, FormatId::Dxf, &ReadLimits::STANDARD).expect("the DXF is read back");
    assert_eq!(back.unit, FileUnitSeen::Stated(FileUnit::Millimetre), "the DXF names no unit");
    if !back.left_out.is_empty() {
        failures.push(format!("left out {:?}", back.left_out));
    }
    let kinds_match = back.curves.len() == written.len()
        && written.iter().zip(&back.curves).all(|(w, g)| std::mem::discriminant(w) == std::mem::discriminant(g));
    if kinds_match {
        for (want, got) in written.iter().zip(&back.curves) {
            let off = apart(&Pair { want, got });
            if off > 0.01 {
                failures.push(format!("{want:?} came back {off:.4} mm off: {got:?}"));
            }
        }
    } else {
        failures.push(format!("read back as {:?}, not two ellipses and one spline", back.curves));
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn an_ellipse_written_to_svg_is_an_elliptical_arc() {
    let bytes = write_drawing(&curves()[..2], FormatId::Svg).expect("the SVG is written");
    let text = String::from_utf8(bytes).expect("an SVG of text");
    let paths: Vec<&str> = text.lines().filter(|l| l.contains("<path")).collect();
    assert!(
        paths.len() == 2 && paths.iter().all(|l| l.contains(" A ") && !l.contains(" L ")),
        "the ellipses went out as {paths:?}"
    );
}

/// A curve and the element of SVG it must go out as.
struct Element {
    curve: Curve,
    tag: &'static str,
}

#[test]
fn every_curve_goes_out_to_svg_as_the_element_it_is() {
    let rows = [
        Element {
            curve: Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } }),
            tag: "<line",
        },
        Element {
            curve: Curve::Round(Arc2 {
                centre: Point2 { x: 70.0, y: 40.0 },
                radius: 15.0,
                start: Angle::ZERO,
                sweep: Sweep::Whole,
            }),
            tag: "<circle",
        },
        // from (0, 0) counter-clockwise about (10, 0) to (10, 10)
        Element {
            curve: Curve::Round(Arc2 {
                centre: Point2 { x: 10.0, y: 0.0 },
                radius: 10.0,
                start: Angle::HALF_TURN,
                sweep: Sweep::Part(Angle::degrees(270.0)),
            }),
            tag: "<path",
        },
    ];
    let all: Vec<Curve> = rows.iter().map(|r| r.curve.clone()).collect();
    let text = String::from_utf8(write_drawing(&all, FormatId::Svg).expect("the SVG is written")).expect("text");
    let mut failures = Vec::new();
    if !text.contains("<svg") {
        failures.push("no root element".to_owned());
    }
    for Element { curve, tag } in &rows {
        let one = String::from_utf8(write_drawing(std::slice::from_ref(curve), FormatId::Svg).expect("written"))
            .expect("text");
        let tags = ["<line", "<circle", "<path"].iter().filter(|t| one.contains(**t)).copied().collect::<Vec<_>>();
        if tags != [*tag] {
            failures.push(format!("{curve:?} went out as {tags:?}, not {tag}"));
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
