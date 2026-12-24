//! THE WELD OF A SKETCH joins coincident ends and never distinct centres: three circles drawn about one point keep
//! three centres and three radii through the cut that welds the sketch after it.

use std::collections::BTreeSet;

use qymcad_doc::{EntityKind, Id, SketchPointRec, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{LineBy, OpRequest, Shape, SketchOp, Spot, TrimAt};

use crate::bench::{Bench, Circle};
use crate::kit::{Leg, lines};

/// The centre the three circles are drawn about, off the origin of the sketch.
const ABOUT: Point2 = Point2 { x: 20.0, y: 10.0 };

/// The radii of the three circles, mm.
const RADII: [f64; 3] = [1.5, 3.0, 6.0];

/// The centres and the radii of the circles of `sketch`, the radii in order.
struct Rounds {
    centres: BTreeSet<Id<SketchPointRec>>,
    radii: Vec<f64>,
}

fn rounds(sketch: &SketchRec) -> Rounds {
    let mut centres = BTreeSet::new();
    let mut radii = Vec::new();
    for entity in sketch.entities.iter() {
        if let EntityKind::Circle { centre, .. } = &entity.kind {
            let _new = centres.insert(*centre);
            radii.extend(sketch.radius_of(entity).map(|r| r.mm));
        }
    }
    radii.sort_by(f64::total_cmp);
    Rounds { centres, radii }
}

#[test]
fn three_circles_about_one_point_keep_three_centres_and_their_radii_through_a_cut() {
    let mut bench = Bench::new("ported-welds-concentric");
    let sketch = bench.sketch();
    for radius in RADII {
        bench.circle(sketch, Circle { centre: ABOUT, radius });
    }
    // a line under them, its ends away from the centre, trimmed where it runs inside the widest circle: the cut
    // welds the sketch after it
    let line =
        lines(&mut bench, sketch, &[Leg { from: Point2 { x: 10.0, y: 6.0 }, to: Point2 { x: 30.0, y: 6.0 } }])[0];
    bench.run(&OpRequest::Sketch(SketchOp::Trim(TrimAt { sketch, entity: line, near: Point2 { x: 20.0, y: 6.0 } })));
    let held = bench.sketch_held(sketch);
    let pieces = held.entities.iter().filter(|e| matches!(e.kind, EntityKind::Line(_))).count();
    assert_eq!(pieces, 2, "the trim left {pieces} piece(s) of the line, not the two outside the widest circle");
    let found = rounds(&held);
    assert_eq!(found.centres.len(), 3, "the three circles share {} centre(s)", found.centres.len());
    let kept = found.radii.len() == 3 && found.radii.iter().zip(RADII).all(|(got, want)| (got - want).abs() < 1e-6);
    assert!(kept, "the radii are {:?}, not {RADII:?}", found.radii);
}

/// The centre of the one circle of `sketch`, and its radius.
fn the_circle(sketch: &SketchRec) -> Option<OneRound> {
    sketch.entities.iter().find_map(|e| match &e.kind {
        EntityKind::Circle { centre, .. } => sketch.radius_of(e).map(|r| OneRound { centre: *centre, radius: r.mm }),
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
    })
}

/// A circle by its centre and its radius.
struct OneRound {
    centre: Id<SketchPointRec>,
    radius: f64,
}

/// A shape drawn about the centre of a circle, and the name of the row.
struct AboutCentre {
    name: &'static str,
    shape: fn(Id<SketchPointRec>) -> Shape,
}

/// A CIRCLE KEEPS ITS OWN CENTRE AND ITS RADIUS WHEN A SHAPE IS DRAWN ABOUT ITS CENTRE: a circle of 10 about the origin,
/// then an arc, a hexagon or a slot drawn from its centre: the circle keeps a centre no other curve stands on and its
/// radius of 10 after the solve.
#[test]
fn a_circle_keeps_its_own_centre_and_radius_when_a_shape_is_drawn_about_it() {
    use qymcad_ops::{ArcBy, PolygonBy, PolygonFit, SlotBy};
    let rows = [
        AboutCentre {
            name: "an arc",
            shape: |centre| {
                Shape::Arc(ArcBy::Centre {
                    centre: Spot::On(centre),
                    start: Spot::At(Point2 { x: 5.0, y: 0.0 }),
                    end: Point2 { x: 0.0, y: 5.0 },
                    turning: qymcad_doc::Turning::CounterClockwise,
                })
            },
        },
        AboutCentre {
            name: "a hexagon",
            shape: |centre| {
                Shape::Polygon(PolygonBy {
                    first: Spot::On(centre),
                    second: Point2 { x: 5.0, y: 0.0 },
                    sides: qymcad_doc::ValueInput::Literal(6.0),
                    fit: PolygonFit::Inscribed,
                })
            },
        },
        AboutCentre {
            name: "a slot",
            shape: |centre| {
                Shape::Slot(SlotBy {
                    first: Spot::On(centre),
                    second: Point2 { x: 30.0, y: 0.0 },
                    width: qymcad_doc::ValueInput::Literal(8.0),
                })
            },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-welds-about-{}", row.name.replace(' ', "-")));
        let sketch = bench.sketch();
        bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 10.0 });
        let Some(before) = the_circle(&bench.sketch_held(sketch)) else {
            faults.push(format!("{}: GUARD: no circle drawn", row.name));
            continue;
        };
        let _drawn = bench.draw(sketch, (row.shape)(before.centre));
        let held = bench.sketch_held(sketch);
        let Some(after) = the_circle(&held) else {
            faults.push(format!("{}: the circle is gone", row.name));
            continue;
        };
        let shared = held
            .entities
            .iter()
            .filter(|e| !matches!(e.kind, EntityKind::Circle { .. }))
            .any(|e| e.kind.stands_on(|on| on == after.centre));
        if shared {
            faults.push(format!("{}: another curve stands on the circle's centre", row.name));
        }
        if (after.radius - 10.0).abs() > 1e-3 {
            faults.push(format!("{}: the circle's radius came to {}", row.name, after.radius));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A STITCH OF CLOSE POINTS LEAVES THE POINTS OF THE FRAME: the origin, the anchor and the guides of the axes stand a
/// unit apart, closer than the 2 mm a line tool stitches within; a line drawn from each of them out to the right, and
/// another from 0.7 mm above each out to the left; stitched at 2, the ends standing by a point of the frame come to
/// it and all four points of the frame stay.
#[test]
fn a_stitch_of_close_points_leaves_the_points_of_the_frame() {
    let mut bench = Bench::new("ported-welds-frame");
    let sketch = bench.sketch();
    let held = bench.sketch_held(sketch);
    let frame: Vec<Id<SketchPointRec>> = held.frame.points().collect();
    let places: Vec<Point2> = frame.iter().filter_map(|p| held.point_at(*p)).collect();
    for (point, at) in frame.iter().zip(&places) {
        let out = Point2 { x: at.x + 30.0, y: at.y };
        let _from = bench.draw(sketch, Shape::Line(LineBy { from: Spot::On(*point), to: Spot::At(out) }));
        let by = Point2 { x: at.x, y: at.y + 0.7 };
        let back = Point2 { x: at.x - 30.0, y: at.y + 0.7 };
        let _beside = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(by), to: Spot::At(back) }));
    }
    let before = bench.sketch_held(sketch).points.len();
    let stitch = qymcad_ops::Stitch { sketch, within: qymcad_math::Length::mm(2.0) };
    let _stitched = bench.outcome(&OpRequest::Sketch(SketchOp::Stitch(stitch)));
    let held = bench.sketch_held(sketch);
    assert!(held.points.len() < before, "GUARD: the stitch made no two points one");
    let gone: Vec<Id<SketchPointRec>> = frame.iter().copied().filter(|p| held.points.get(*p).is_none()).collect();
    assert!(gone.is_empty(), "the stitch took the points of the frame {gone:?}");
}
