//! A CORNER IS CUT BY THE SIZE GIVEN AND KEEPS IT AS A DIMENSION: on a square corner of two lines 30 long, held
//! horizontal and upright with their far ends fixed, a rounding is given by its radius, its chord or its arc and
//! keeps that size - changed to 6 afterwards it moves the rounding; a chamfer is given by its cut, by two legs (the
//! first along the line named first) or by a leg and an angle and keeps its legs and angle; a size the corner cannot
//! take is refused; every corner of a 40 x 30 rectangle rounded by a chord of 4 gives four arcs 4 across; a symmetric
//! chamfer of 3 is dimensioned between the ends of its cut and never from the sharp, and follows that dimension to 5
//! with its legs equal; every corner of the square picked is rounded and
//! the square beside it stays sharp.

use std::f64::consts::{PI, SQRT_2};

use qymcad_curve2::Curve;
use qymcad_doc::{ConstraintKind, DimensionValue, EntityRec, Id, SketchRec, ValueKey};
use qymcad_math::Point2;
use qymcad_ops::{AddConstraint, CornerCut, CornerSet, CornerTool, HeldTie, OpRequest, RectBy, Shape, SketchOp, Spot};
use qymcad_session::OpOutcome;

use crate::bench::Bench;
use crate::kit::{Leg, closed_areas, corner_cut, lines, lit, point_at};

/// Equal within what the solver leaves: a radius worked back from a solved chord is off by 1.7e-6.
const NEAR: f64 = 1e-5;

/// The square corner: the horizontal line from (30, 0) to the corner at the origin, the upright from it to (0, 30).
struct Corner {
    bench: Bench,
    sketch: Id<SketchRec>,
    horizontal: Id<EntityRec>,
    upright: Id<EntityRec>,
}

fn corner(name: &str) -> Corner {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let legs = [
        Leg { from: Point2 { x: 30.0, y: 0.0 }, to: Point2 { x: 0.0, y: 0.0 } },
        Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 0.0, y: 30.0 } },
    ];
    let drawn = lines(&mut bench, sketch, &legs);
    let held = bench.sketch_held(sketch);
    let at = |x, y| point_at(&held, Point2 { x, y }).expect("a point of the corner");
    let far_x = at(30.0, 0.0);
    let origin = at(0.0, 0.0);
    let far_y = at(0.0, 30.0);
    for kind in [
        ConstraintKind::Horizontal { first: far_x, second: origin },
        ConstraintKind::Vertical { first: origin, second: far_y },
        ConstraintKind::Fixed { point: far_x },
        ConstraintKind::Fixed { point: far_y },
    ] {
        bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint { sketch, kind, if_held: HeldTie::Refused })));
    }
    Corner { bench, sketch, horizontal: drawn[0], upright: drawn[1] }
}

/// The cut of the corner by `tool`, the first curve named `first`.
fn cut(c: &Corner, first: Id<EntityRec>, tool: CornerTool) -> OpRequest {
    let second = if first == c.horizontal { c.upright } else { c.horizontal };
    let corners = CornerSet::Pair { first, second, near: Point2 { x: 1.0, y: 1.0 } };
    corner_cut(c.sketch, corners, tool)
}

/// The dimensions of the sketch laid after `before` of them, in the order laid.
fn laid_after(bench: &Bench, sketch: Id<SketchRec>, before: usize) -> Vec<ValueKey> {
    let held = bench.sketch_held(sketch);
    held.constraints
        .iter()
        .filter(|c| c.dimension().is_some())
        .skip(before)
        .map(|c| ValueKey::Dimension(DimensionValue { sketch, constraint: c.id }))
        .collect()
}

fn dimensions(bench: &Bench, sketch: Id<SketchRec>) -> usize {
    bench.sketch_held(sketch).constraints.iter().filter(|c| c.dimension().is_some()).count()
}

/// What the rounding of the sketch measures: its radius, its chord and the length of its arc.
#[derive(Debug)]
struct Measured {
    radius: f64,
    chord: f64,
    arc: f64,
}

fn roundings(sketch: &SketchRec) -> Vec<Measured> {
    sketch
        .entities
        .iter()
        .filter_map(|e| sketch.curve(e))
        .filter_map(|curve| match &curve {
            Curve::Round(arc) => curve.ends().map(|ends| Measured {
                radius: arc.radius,
                chord: ends.start.distance(ends.end),
                arc: curve.length(),
            }),
            Curve::Line(_) | Curve::Oval(_) | Curve::Spline(_) => None,
        })
        .collect()
}

/// A size the corner cannot take, and its tool.
struct Too {
    name: &'static str,
    tool: CornerTool,
}

/// A size of a rounding, the radius it makes on a square corner, and what it is read by.
struct Rounding {
    name: &'static str,
    tool: fn(f64) -> CornerTool,
    radius_of: fn(f64) -> f64,
    read: fn(&Measured) -> f64,
}

#[test]
fn a_rounding_is_cut_by_its_radius_chord_or_arc_and_keeps_that_size() {
    let roundings_by = [
        Rounding {
            name: "radius",
            tool: |v| CornerTool::Fillet { radius: lit(v) },
            radius_of: |v| v,
            read: |m| m.radius,
        },
        Rounding {
            name: "chord",
            tool: |v| CornerTool::FilletChord { chord: lit(v) },
            radius_of: |v| v / SQRT_2,
            read: |m| m.chord,
        },
        Rounding {
            name: "arc",
            tool: |v| CornerTool::FilletArc { length: lit(v) },
            radius_of: |v| 2.0 * v / PI,
            read: |m| m.arc,
        },
    ];
    let mut faults = Vec::new();
    for by in &roundings_by {
        let mut c = corner(&format!("ported-rounding-{}", by.name));
        let before = dimensions(&c.bench, c.sketch);
        let request = cut(&c, c.horizontal, (by.tool)(5.0));
        if !matches!(c.bench.outcome(&request), OpOutcome::Done { .. }) {
            faults.push(format!("{} 5 refused on a square corner", by.name));
            continue;
        }
        let first = roundings(&c.bench.sketch_held(c.sketch));
        if !first.first().is_some_and(|m| (m.radius - (by.radius_of)(5.0)).abs() < NEAR) {
            faults.push(format!("{} 5: {first:?}, not a radius of {:.4}", by.name, (by.radius_of)(5.0)));
        }
        let Some(kept) = laid_after(&c.bench, c.sketch, before).first().cloned() else {
            faults.push(format!("{} 5: no size kept", by.name));
            continue;
        };
        let _changed = c.bench.set(kept, lit(6.0));
        let after = roundings(&c.bench.sketch_held(c.sketch));
        let moved = after
            .first()
            .is_some_and(|m| (m.radius - (by.radius_of)(6.0)).abs() < NEAR && ((by.read)(m) - 6.0).abs() < NEAR);
        if !moved {
            faults.push(format!("{} changed to 6: {after:?}, not a radius of {:.4}", by.name, (by.radius_of)(6.0)));
        }
    }
    for Too { name, tool } in [
        Too { name: "a chord of 45", tool: CornerTool::FilletChord { chord: lit(45.0) } },
        Too { name: "an arc of 50", tool: CornerTool::FilletArc { length: lit(50.0) } },
    ] {
        let mut c = corner("ported-rounding-too-big");
        let request = cut(&c, c.horizontal, tool);
        if matches!(c.bench.outcome(&request), OpOutcome::Done { .. }) {
            faults.push(format!("{name} on lines of 30 was taken"));
        }
    }
    let mut bench = Bench::new("ported-rounding-rectangle");
    let sketch = bench.sketch();
    let _rect = bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            opposite: Point2 { x: 40.0, y: 30.0 },
        }),
    );
    let request = corner_cut(sketch, CornerSet::All, CornerTool::FilletChord { chord: lit(4.0) });
    let _rounded = bench.outcome(&request);
    let chords: Vec<f64> = roundings(&bench.sketch_held(sketch)).iter().map(|m| m.chord).collect();
    if chords.len() != 4 || chords.iter().any(|c| (c - 4.0).abs() > NEAR) {
        faults.push(format!("every corner of the rectangle by a chord of 4: {chords:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Whether a point of `sketch` stands at `at`.
fn has_point(sketch: &SketchRec, at: Point2) -> bool {
    point_at(sketch, at).is_some()
}

#[test]
fn a_chamfer_is_cut_by_its_cut_two_legs_or_a_leg_and_an_angle_and_keeps_them() {
    let mut faults = Vec::new();
    let leg = |cut: f64| cut / SQRT_2;
    // a symmetric cut of 5: legs of 5 / sqrt 2; its dimension changed to 7 keeps it symmetric
    let mut c = corner("ported-chamfer-equal");
    let before = dimensions(&c.bench, c.sketch);
    c.bench.run(&cut(&c, c.horizontal, CornerTool::ChamferEqual { cut: lit(5.0) }));
    let held = c.bench.sketch_held(c.sketch);
    if !has_point(&held, Point2 { x: leg(5.0), y: 0.0 }) || !has_point(&held, Point2 { x: 0.0, y: leg(5.0) }) {
        faults.push(format!("a cut of 5 does not cut {:.4} off both lines", leg(5.0)));
    }
    if let Some(kept) = laid_after(&c.bench, c.sketch, before).first().cloned() {
        let _changed = c.bench.set(kept, lit(7.0));
        let held = c.bench.sketch_held(c.sketch);
        if !has_point(&held, Point2 { x: leg(7.0), y: 0.0 }) || !has_point(&held, Point2 { x: 0.0, y: leg(7.0) }) {
            faults.push(format!("the cut changed to 7 did not move both ends to {:.4}", leg(7.0)));
        }
    } else {
        faults.push("a cut of 5 keeps no size".to_owned());
    }
    // two legs, 5 along the line named first and 3 along the other; the second changed to 4 moves its end alone
    let mut c = corner("ported-chamfer-two");
    let before = dimensions(&c.bench, c.sketch);
    c.bench.run(&cut(&c, c.horizontal, CornerTool::Chamfer { first: lit(5.0), second: lit(3.0) }));
    let held = c.bench.sketch_held(c.sketch);
    if !has_point(&held, Point2 { x: 5.0, y: 0.0 }) || !has_point(&held, Point2 { x: 0.0, y: 3.0 }) {
        faults.push("two legs, the horizontal line first: not 5 along it and 3 up".to_owned());
    }
    if let Some(second) = laid_after(&c.bench, c.sketch, before).get(1).cloned() {
        let _changed = c.bench.set(second, lit(4.0));
        let held = c.bench.sketch_held(c.sketch);
        if !has_point(&held, Point2 { x: 0.0, y: 4.0 }) || !has_point(&held, Point2 { x: 5.0, y: 0.0 }) {
            faults.push("the second leg changed to 4 did not move its end alone".to_owned());
        }
    } else {
        faults.push("two legs keep fewer than two sizes".to_owned());
    }
    let mut c = corner("ported-chamfer-two-upright");
    c.bench.run(&cut(&c, c.upright, CornerTool::Chamfer { first: lit(5.0), second: lit(3.0) }));
    let held = c.bench.sketch_held(c.sketch);
    if !has_point(&held, Point2 { x: 0.0, y: 5.0 }) || !has_point(&held, Point2 { x: 3.0, y: 0.0 }) {
        faults.push("two legs, the upright first: not 5 up it and 3 along the other".to_owned());
    }
    // a leg of 5 at 30 deg from the first line: the other leg is 5 tan 30; the angle changed to 45 brings it to 5
    let second = 5.0 * 30f64.to_radians().tan();
    let mut c = corner("ported-chamfer-angle");
    let before = dimensions(&c.bench, c.sketch);
    c.bench.run(&cut(&c, c.horizontal, CornerTool::ChamferAngle { leg: lit(5.0), angle: lit(30.0) }));
    let held = c.bench.sketch_held(c.sketch);
    if !has_point(&held, Point2 { x: 5.0, y: 0.0 }) || !has_point(&held, Point2 { x: 0.0, y: second }) {
        faults.push(format!("a leg of 5 at 30 deg: not 5 along the line and {second:.3} up"));
    }
    if let Some(angle) = laid_after(&c.bench, c.sketch, before).get(1).cloned() {
        let _changed = c.bench.set(angle, lit(45.0));
        if !has_point(&c.bench.sketch_held(c.sketch), Point2 { x: 0.0, y: 5.0 }) {
            faults.push("the angle changed to 45 deg did not bring the other end to 5".to_owned());
        }
    } else {
        faults.push("a leg and an angle keep fewer than two sizes".to_owned());
    }
    // what the corner cannot take
    for Too { name, tool } in [
        Too { name: "an angle of 95 deg", tool: CornerTool::ChamferAngle { leg: lit(5.0), angle: lit(95.0) } },
        Too {
            name: "a second leg of 40 on a line of 30",
            tool: CornerTool::Chamfer { first: lit(5.0), second: lit(40.0) },
        },
    ] {
        let mut c = corner("ported-chamfer-too-big");
        let request = cut(&c, c.horizontal, tool);
        if matches!(c.bench.outcome(&request), OpOutcome::Done { .. }) {
            faults.push(format!("{name} on the square corner was taken"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A 4 x 4 square with every corner rounded by `radius` holds 16 - (4 - pi) r^2, a circle of pi 4 at a radius of 2.
fn rounded_square(radius: f64) -> f64 {
    16.0 - (4.0 - PI) * radius * radius
}

/// Whether every corner is cut by one request or each by its own, one after another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    AtOnce,
    InTurn,
}

/// A SQUARE ROUNDED AT EVERY CORNER, AT ONCE OR ONE CORNER AFTER ANOTHER, IS ONE CONTOUR OF ITS AREA: a 4 x 4 square
/// rounded by 1, 1.8 and 2 - at 2 a circle - is one closed contour of 16 - (4 - pi) r^2, whether every corner is cut
/// at once or each corner after the one before, as the tool does it a click at a time.
#[test]
fn a_square_rounded_at_every_corner_at_once_or_in_turn_is_one_contour_of_its_area() {
    let mut faults = Vec::new();
    for radius in [1.0, 1.8, 2.0] {
        for order in [Order::AtOnce, Order::InTurn] {
            let mut bench = Bench::new(&format!("ported-rounded-square-{radius}-{order:?}"));
            let sketch = bench.sketch();
            let first = Spot::At(Point2 { x: 0.0, y: 0.0 });
            let _rect = bench.draw(sketch, Shape::Rect(RectBy::Corners { first, opposite: Point2 { x: 4.0, y: 4.0 } }));
            let tool = || CornerTool::Fillet { radius: lit(radius) };
            if order == Order::AtOnce {
                let _all = bench.outcome(&corner_cut(sketch, CornerSet::All, tool()));
            } else {
                for corner in [
                    Point2 { x: 0.0, y: 0.0 },
                    Point2 { x: 4.0, y: 0.0 },
                    Point2 { x: 4.0, y: 4.0 },
                    Point2 { x: 0.0, y: 4.0 },
                ] {
                    let Some(vertex) = point_at(&bench.sketch_held(sketch), corner) else { continue };
                    let _one = bench.outcome(&corner_cut(sketch, CornerSet::Vertex(vertex), tool()));
                }
            }
            let areas = closed_areas(&bench.sketch_held(sketch));
            let want = rounded_square(radius);
            if areas.len() != 1 || areas.iter().any(|a| (a - want).abs() > 0.02) {
                faults.push(format!("r {radius}, {order:?}: closed contours {areas:?}, not one of {want:.3}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_symmetric_chamfer_is_dimensioned_between_the_ends_of_its_cut_and_follows_it() {
    let mut bench = Bench::new("ported-corner-sizes-symmetric");
    let sketch = bench.sketch();
    let legs = [
        Leg { from: Point2::ORIGIN, to: Point2 { x: 20.0, y: 0.0 } },
        Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 20.0 } },
    ];
    let sides = lines(&mut bench, sketch, &legs);
    let sharp = point_at(&bench.sketch_held(sketch), Point2 { x: 20.0, y: 0.0 }).expect("the corner");
    let before = bench.sketch_held(sketch);
    let chamfer = CornerCut {
        sketch,
        corners: CornerSet::Pair { first: sides[0], second: sides[1], near: Point2 { x: 19.0, y: 1.0 } },
        tool: CornerTool::ChamferEqual { cut: lit(3.0) },
    };
    bench.run(&OpRequest::Sketch(SketchOp::Corner(chamfer)));
    let s = bench.sketch_held(sketch);
    let cut = s
        .entities
        .iter()
        .filter(|e| before.entities.get(e.id).is_none())
        .find_map(|e| if let qymcad_doc::EntityKind::Line(l) = e.kind { Some(l) } else { None })
        .expect("the cut");
    let place = |p| s.point_at(p).expect("an end of the cut");
    let mut faults = Vec::new();
    if (place(cut.start).distance(place(cut.end)) - 3.0).abs() > NEAR {
        faults.push(format!("a cut of 3 is {:.6} long", place(cut.start).distance(place(cut.end))));
    }
    let on_cut = s.constraints.iter().find(|c| {
        c.dimension.is_some()
            && matches!(c.kind, ConstraintKind::Distance { first, second, .. }
                if [first, second] == [cut.start, cut.end] || [first, second] == [cut.end, cut.start])
    });
    if s.constraints.iter().any(|c| {
        c.dimension.is_some()
            && matches!(c.kind, ConstraintKind::Distance { first, second, .. } if first == sharp || second == sharp)
    }) {
        faults.push("a dimension of the symmetric chamfer is measured from the sharp".to_owned());
    }
    let on_cut = on_cut.map(|c| c.id).expect("a dimension stands on the two ends of the cut");
    let _five = bench
        .set(ValueKey::Dimension(DimensionValue { sketch, constraint: on_cut }), qymcad_doc::ValueInput::Literal(5.0));
    bench.settle();
    let s = bench.sketch_held(sketch);
    let place = |p| s.point_at(p).expect("an end of the cut");
    let corner = Point2 { x: 20.0, y: 0.0 };
    let legs = [place(cut.start).distance(corner), place(cut.end).distance(corner)];
    if (place(cut.start).distance(place(cut.end)) - 5.0).abs() > NEAR || (legs[0] - legs[1]).abs() > NEAR {
        faults.push(format!(
            "the cut set to 5 is {:.6} long, its legs {legs:?}",
            place(cut.start).distance(place(cut.end))
        ));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn every_corner_of_the_square_picked_is_rounded_and_the_square_beside_stays_sharp() {
    let mut bench = Bench::new("ported-corner-sizes-picked");
    let sketch = bench.sketch();
    let square = |x: f64| {
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x, y: 0.0 }),
            opposite: Point2 { x: x + 20.0, y: 20.0 },
        })
    };
    let picked = crate::bench::curves(&bench.draw(sketch, square(0.0)));
    bench.draw(sketch, square(40.0));
    let rounding =
        CornerCut { sketch, corners: CornerSet::Curves(picked), tool: CornerTool::Fillet { radius: lit(3.0) } };
    bench.run(&OpRequest::Sketch(SketchOp::Corner(rounding)));
    let areas = closed_areas(&bench.sketch_held(sketch));
    let bite = (4.0 - PI) * 9.0;
    let rounded = areas.iter().any(|a| (a - (400.0 - bite)).abs() < 1e-3);
    let sharp = areas.iter().any(|a| (a - 400.0).abs() < 1e-6);
    assert!(
        areas.len() == 2 && rounded && sharp,
        "regions of {areas:?}: not one rounded of {:.3} and one sharp of 400",
        400.0 - bite
    );
}

/// An ellipse: its centre and its two semi-axes, the longer first.
#[derive(Clone, Copy, Debug)]
struct Oval {
    centre: Point2,
    major: f64,
    minor: f64,
}

impl Oval {
    /// Whether it stands as `want` within [`NEAR`].
    fn near(self, want: Oval) -> bool {
        self.centre.distance(want.centre) < NEAR
            && (self.major - want.major).abs() < NEAR
            && (self.minor - want.minor).abs() < NEAR
    }
}

/// The ellipse of the one rounding of two distances of `held`.
fn stretched_of(held: &SketchRec) -> Option<Oval> {
    held.entities.iter().find_map(|e| match e.kind {
        qymcad_doc::EntityKind::Ellipse { frame, span: Some(_), .. } => {
            let centre = held.point_at(frame.centre)?;
            let major = held.point_at(frame.major)?.distance(centre);
            let minor = held.point_at(frame.minor)?.distance(centre);
            Some(Oval { centre, major: major.max(minor), minor: major.min(minor) })
        }
        qymcad_doc::EntityKind::Ellipse { .. }
        | qymcad_doc::EntityKind::Line(_)
        | qymcad_doc::EntityKind::Arc(_)
        | qymcad_doc::EntityKind::Circle { .. }
        | qymcad_doc::EntityKind::Spline { .. } => None,
    })
}

/// A ROUNDING OF TWO DISTANCES TOUCHES EACH LINE AT ITS OWN DISTANCE: the square corner rounded 5 along the horizontal
/// line and 3 up the upright - it touches them at (5, 0) and (0, 3), an arc of the ellipse about (5, 3) of semi-axes 5
/// and 3; its second distance changed to 4 moves its end on the upright alone, the ellipse then about (5, 4). Reported
/// behaviour: the rounding of a sketch had no way of two distances.
#[test]
fn a_rounding_of_two_distances_touches_each_line_at_its_own_distance_and_keeps_them() {
    let mut faults = Vec::new();
    let mut c = corner("rounding-two-distances");
    let before = dimensions(&c.bench, c.sketch);
    c.bench.run(&cut(&c, c.horizontal, CornerTool::FilletTwo { first: lit(5.0), second: lit(3.0) }));
    let held = c.bench.sketch_held(c.sketch);
    if !has_point(&held, Point2 { x: 5.0, y: 0.0 }) || !has_point(&held, Point2 { x: 0.0, y: 3.0 }) {
        faults.push("distances 5 and 3: not touching at (5, 0) and (0, 3)".to_owned());
    }
    let ellipse = stretched_of(&held);
    let near = |got: Option<Oval>, want: Oval| got.is_some_and(|g| g.near(want));
    if !near(ellipse, Oval { centre: Point2 { x: 5.0, y: 3.0 }, major: 5.0, minor: 3.0 }) {
        faults.push(format!("distances 5 and 3: the ellipse {ellipse:?}, not about (5, 3) of 5 and 3"));
    }
    if let Some(second) = laid_after(&c.bench, c.sketch, before).get(1).cloned() {
        let _changed = c.bench.set(second, lit(4.0));
        let held = c.bench.sketch_held(c.sketch);
        if !has_point(&held, Point2 { x: 0.0, y: 4.0 }) || !has_point(&held, Point2 { x: 5.0, y: 0.0 }) {
            faults.push("the second distance changed to 4 did not move its end alone".to_owned());
        }
        let ellipse = stretched_of(&held);
        if !near(ellipse, Oval { centre: Point2 { x: 5.0, y: 4.0 }, major: 5.0, minor: 4.0 }) {
            faults.push(format!("the second distance 4: the ellipse {ellipse:?}, not about (5, 4) of 5 and 4"));
        }
    } else {
        faults.push("two distances keep fewer than two sizes".to_owned());
    }
    // the rounding sized again as the fillet reopened on its arc sizes it: 5 and 4, the end on the upright moves alone
    let mut c = corner("rounding-two-distances-resized");
    c.bench.run(&cut(&c, c.horizontal, CornerTool::FilletTwo { first: lit(5.0), second: lit(3.0) }));
    let held = c.bench.sketch_held(c.sketch);
    let arc = held.entities.iter().find(|e| matches!(e.kind, qymcad_doc::EntityKind::Ellipse { .. })).map(|e| e.id);
    if let Some(corner) = arc {
        let tool = CornerTool::FilletTwo { first: lit(5.0), second: lit(4.0) };
        let _resized = c.bench.run(&OpRequest::Sketch(SketchOp::SetCornerSize(qymcad_ops::CornerSize {
            sketch: c.sketch,
            corner,
            tool,
        })));
        let held = c.bench.sketch_held(c.sketch);
        if !has_point(&held, Point2 { x: 0.0, y: 4.0 }) || !has_point(&held, Point2 { x: 5.0, y: 0.0 }) {
            faults.push("the rounding sized again to 5 and 4 does not touch at (5, 0) and (0, 4)".to_owned());
        }
    } else {
        faults.push("GUARD the rounding of two distances lays an arc of an ellipse".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
