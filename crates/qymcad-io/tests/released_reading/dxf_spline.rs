//! A DXF SPLINE WHOSE NUMBERS MAKE NO CURVE IS LEFT OUT AND NAMED, not a reason for the program to end.
//!
//! The range of a spline is two of its knots, and clamping a parameter into a range whose low end is above the high
//! one, or is not a number, panics - from the UI thread, ending the program; a knot, a weight or a point that is not
//! finite let NaN corners into the sketch. Such a spline is drawn through its fit points when it has them (they lie on
//! the curve) and named as drawn so, and otherwise left out and named as invalid - each spline once.

use dxf::entities::{Entity, EntityType, Spline};
use dxf::{Drawing, Point};
use qymcad_io::{DrawingCurves, FormatId, LeftOutCount, LeftOutWhy};

use crate::drawing::{left, left_for, read};

/// The knots of a Bezier: one span from 0 to 1.
const BEZIER: [f64; 8] = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];

/// A drawing of one cubic with the control points of a Bezier from (0, 0) to (40, 0), its knots `knots`, its fit
/// points `fit`, with `change` made to it; saved as R2013 (splines came with R13), read.
fn drawing_with(knots: Vec<f64>, fit: Vec<Point>, change: impl FnOnce(&mut Spline)) -> DrawingCurves {
    let mut d = Drawing::new();
    d.header.version = dxf::enums::AcadVersion::R2013;
    let mut sp = Spline { degree_of_curve: 3, knot_values: knots, ..Default::default() };
    sp.control_points = vec![
        Point::new(0.0, 0.0, 0.0),
        Point::new(10.0, 20.0, 0.0),
        Point::new(30.0, -20.0, 0.0),
        Point::new(40.0, 0.0, 0.0),
    ];
    sp.fit_points = fit;
    change(&mut sp);
    d.add_entity(Entity::new(EntityType::Spline(sp)));
    let mut bytes = Vec::new();
    d.save(&mut bytes).expect("the drawing is written");
    read(FormatId::Dxf, &bytes).expect("the drawing is read")
}

fn drawing_of(knots: Vec<f64>, fit: Vec<Point>) -> DrawingCurves {
    drawing_with(knots, fit, |_| {})
}

/// What a drawing names: the kinds not read, left out as invalid, and drawn another way.
#[derive(Debug, PartialEq)]
struct Named {
    not_read: Vec<LeftOutCount>,
    invalid: Vec<LeftOutCount>,
    redrawn: Vec<LeftOutCount>,
}

fn named(d: &DrawingCurves) -> Named {
    Named {
        not_read: left_for(d, LeftOutWhy::NotRead),
        invalid: left_for(d, LeftOutWhy::Invalid),
        redrawn: left_for(d, LeftOutWhy::Redrawn),
    }
}

/// One spline left out as invalid, and nothing else named.
fn invalid() -> Named {
    Named { not_read: Vec::new(), invalid: vec![left("SPLINE", 1, LeftOutWhy::Invalid)], redrawn: Vec::new() }
}

fn nothing() -> Named {
    Named { not_read: Vec::new(), invalid: Vec::new(), redrawn: Vec::new() }
}

/// Every corner of every curve read is a number.
fn corners_finite(d: &DrawingCurves) -> bool {
    d.curves.iter().filter_map(qymcad_curve2::Curve::ends).all(|e| e.start.is_finite() && e.end.is_finite())
}

#[test]
fn knots_out_of_order_leave_the_spline_out() {
    let got = drawing_of(vec![1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0], Vec::new());
    assert!(got.curves.is_empty(), "a spline with its range backwards drew {} curves", got.curves.len());
    assert_eq!(named(&got), invalid(), "the spline left out is not named once, as invalid");
}

#[test]
fn a_knot_that_is_not_a_number_leaves_the_spline_out() {
    let got = drawing_of(vec![0.0, 0.0, 0.0, 0.0, f64::NAN, 1.0, 1.0, 1.0], Vec::new());
    assert!(corners_finite(&got), "a NaN knot let corners that are not numbers into the sketch");
    assert_eq!(named(&got), invalid(), "the spline left out is not named once, as invalid");
}

#[test]
fn bad_knots_with_fit_points_run_through_the_fit_points() {
    let fit = vec![Point::new(0.0, 0.0, 0.0), Point::new(20.0, 0.0, 0.0), Point::new(40.0, 0.0, 0.0)];
    let got = drawing_of(vec![1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0], fit);
    for (x, y) in [(0.0, 0.0), (20.0, 0.0), (40.0, 0.0)] {
        let target = qymcad_math::Point2 { x, y };
        let off = got
            .curves
            .iter()
            .map(|c| {
                (0..=4000)
                    .map(|k| crate::drawing::at(c, f64::from(k) / 4000.0).distance(target))
                    .fold(f64::MAX, f64::min)
            })
            .fold(f64::MAX, f64::min);
        assert!(off < 1e-9, "the spline does not run through its fit point ({x}, {y}): {off:e} off it");
    }
    let want =
        Named { not_read: Vec::new(), invalid: Vec::new(), redrawn: vec![left("SPLINE", 1, LeftOutWhy::Redrawn)] };
    assert_eq!(named(&got), want, "a spline drawn through its fit points is not named once, as redrawn");
}

/// A SOUND SPLINE IS NAMED NOWHERE, nor is one given by its fit points alone.
#[test]
fn sound_splines_are_not_named_invalid() {
    let got = drawing_of(BEZIER.to_vec(), Vec::new());
    assert!(!got.curves.is_empty(), "a sound spline drew nothing");
    assert_eq!(named(&got), nothing(), "what is named of a sound spline");
    let fit = vec![Point::new(0.0, 0.0, 0.0), Point::new(20.0, 0.0, 0.0), Point::new(40.0, 0.0, 0.0)];
    let got = drawing_with(Vec::new(), fit, |sp| sp.control_points.clear());
    assert!(!got.curves.is_empty(), "a spline of fit points alone drew nothing");
    assert_eq!(named(&got), nothing(), "what is named of a spline of fit points alone");
}

/// The spline is left out and named once, as invalid, and no corner that is not a number comes in.
fn left_out(got: &DrawingCurves) {
    assert!(corners_finite(got), "corners that are not numbers came into the sketch");
    assert_eq!(named(got), invalid(), "the spline left out is not named once, as invalid");
}

/// Every knot the same: the range is empty, and the curve would be one point.
#[test]
fn knots_with_no_range_leave_the_spline_out() {
    left_out(&drawing_of(vec![0.5; 8], Vec::new()));
}

/// Every knot a number, but the range from -1e308 to 1e308 is longer than any number.
#[test]
fn a_range_too_long_for_a_number_leaves_the_spline_out() {
    left_out(&drawing_of(vec![-1e308, -1e308, -1e308, -1e308, 1e308, 1e308, 1e308, 1e308], Vec::new()));
}

/// The range (knots 3 and 4) is in order, but a knot before it goes back: the knots are no B-spline's.
#[test]
fn knots_that_go_back_before_the_range_leave_the_spline_out() {
    left_out(&drawing_of(vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0], Vec::new()));
}

#[test]
fn an_infinite_knot_leaves_the_spline_out() {
    let mut knots = BEZIER.to_vec();
    if let Some(first) = knots.first_mut() {
        *first = f64::NEG_INFINITY;
    }
    left_out(&drawing_of(knots, Vec::new()));
}

#[test]
fn a_weight_of_zero_leaves_the_spline_out() {
    left_out(&drawing_with(BEZIER.to_vec(), Vec::new(), |sp| {
        sp.weight_values = vec![0.0, 1.0, 1.0, 1.0];
    }));
}

#[test]
fn a_control_point_that_is_not_a_number_leaves_the_spline_out() {
    left_out(&drawing_with(BEZIER.to_vec(), Vec::new(), |sp| {
        if let Some(p) = sp.control_points.get_mut(1) {
            p.x = f64::NAN;
        }
    }));
}

#[test]
fn bad_knots_and_a_fit_point_that_is_not_a_number_leave_the_spline_out() {
    let fit = vec![Point::new(0.0, 0.0, 0.0), Point::new(f64::NAN, 0.0, 0.0), Point::new(40.0, 0.0, 0.0)];
    left_out(&drawing_of(vec![1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0], fit));
}
