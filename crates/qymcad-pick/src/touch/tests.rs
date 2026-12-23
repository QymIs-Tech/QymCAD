use qymcad_curve2::{Arc2, Curve, EllipseArc2, Sweep};
use qymcad_math::{Angle, Point2, Vec2};

use super::{TouchAsk, touch_from};

/// A curve, the point a line is drawn from, the pointer and where the line touches the curve.
struct Row {
    what: &'static str,
    curve: Curve,
    from: Point2,
    near: Point2,
    touch: Point2,
}

#[test]
fn a_line_from_a_point_touches_a_circle_and_an_ellipse_where_its_tangent_runs_through_the_point() {
    let half_root_three = 0.5 * 3f64.sqrt();
    let rows = [
        Row {
            what: "a circle of 10 from (20, 0)",
            curve: Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 10.0, start: Angle::ZERO, sweep: Sweep::Whole }),
            from: Point2 { x: 20.0, y: 0.0 },
            near: Point2 { x: 6.0, y: 9.0 },
            touch: Point2 { x: 5.0, y: 10.0 * half_root_three },
        },
        Row {
            what: "an ellipse of 20 by 10 from (40, 0)",
            curve: Curve::Oval(EllipseArc2 {
                centre: Point2::ORIGIN,
                major: Vec2 { x: 20.0, y: 0.0 },
                minor: Vec2 { x: 0.0, y: 10.0 },
                start: Angle::ZERO,
                sweep: Sweep::Whole,
            }),
            from: Point2 { x: 40.0, y: 0.0 },
            near: Point2 { x: 11.0, y: -8.0 },
            touch: Point2 { x: 10.0, y: -10.0 * half_root_three },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let found = touch_from(&row.curve, TouchAsk { from: row.from, start: row.curve.nearest(row.near).t });
        if found.is_none_or(|at| at.distance(row.touch) > 1e-9) {
            faults.push(format!("{}: {found:?}, want {:?}", row.what, row.touch));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
