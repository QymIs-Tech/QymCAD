//! A revolve holds the volume of its turn on the side its turn says: a ring section 10 wide and 10 high turned about
//! an axis holds `f x pi (R^2 - r^2) h` for a turn of a share `f` of a whole one, and lies on the side a turn to one
//! side takes it to, or evenly about the sketch plane when turned both ways; about the Y axis of its sketch and about
//! a construction line drawn off it alike. Turned whole about the X axis of its sketch or a line tilted 45 deg, it holds
//! the volume Pappus gives. A circle turned whole is a torus; a half disc turned about its diameter is a ball.

use std::f64::consts::PI;

use qymcad_doc::{
    Axis2, Combine, EntityUse, FeatureKind, Id, RevolveAxis, RevolveFeature, SketchRec, Turn, Turning, Value, Way,
};
use qymcad_math::{Box3, Point2, Vec2};
use qymcad_ops::{ArcBy, LineBy, Shape, Spot};

use crate::bench::{Bench, Circle, Rect, Want, curves, points};
use crate::kit::{Came, WITHIN, contours_of, make};

/// The section turned: a rectangle 10 wide and 10 high, from 10 to 20 out along X.
fn ring_section(bench: &mut Bench) -> Id<SketchRec> {
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 15.0, y: 5.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
    sketch
}

/// One turn of the table: its angle, deg, which way, and the share of a whole turn it fills.
struct Turned {
    angle: f64,
    way: Way,
    share: f64,
}

/// What the section turns about.
#[derive(Clone, Copy, Debug)]
enum About {
    /// The Y axis of the sketch: the section stands 10 to 20 from it.
    SketchY,
    /// A construction line drawn along Y at x = -10: the section stands 20 to 30 from it.
    Centreline,
}

impl About {
    /// The volume of a whole turn of the section about this axis: pi (R^2 - r^2) 10.
    fn whole(self) -> f64 {
        match self {
            About::SketchY => PI * (400.0 - 100.0) * 10.0,
            About::Centreline => PI * (900.0 - 400.0) * 10.0,
        }
    }
}

/// The revolve of every contour of `sketch` about `axis` by `turn`, as a body of its own.
fn revolve(bench: &Bench, sketch: Id<SketchRec>, axis: RevolveAxis, turn: &Turned) -> FeatureKind {
    FeatureKind::Revolve(RevolveFeature {
        profiles: contours_of(bench, sketch),
        axis,
        turn: Turn { angle: Value::literal(turn.angle), way: turn.way },
        combine: Combine::NewBody,
        faces: Vec::new(),
    })
}

/// Whether the body of a turn of half a whole one or less lies on its side of the sketch plane: a turn forward about +Y
/// takes +X to -Z, so a positive angle one way leaves the body under z = 0, a negative one over it, and a turn both
/// ways stands evenly about it. A turn of more than half reaches both sides and is held by its volume alone.
fn on_its_side(bounds: Box3, turn: &Turned) -> bool {
    let Box3::Spanned(span) = bounds else { return false };
    match turn.way {
        _ if turn.share > 0.5 => true,
        Way::OneWay if turn.angle > 0.0 => span.max.z < 1e-6,
        Way::OneWay => span.min.z > -1e-6,
        Way::BothWays => (span.min.z + span.max.z).abs() < 1e-6,
    }
}

#[test]
fn a_revolve_holds_the_share_of_a_whole_turn_on_its_side_about_either_axis() {
    let turns = [
        Turned { angle: 90.0, way: Way::OneWay, share: 0.25 },
        Turned { angle: 180.0, way: Way::OneWay, share: 0.5 },
        Turned { angle: 270.0, way: Way::OneWay, share: 0.75 },
        Turned { angle: 360.0, way: Way::OneWay, share: 1.0 },
        Turned { angle: -90.0, way: Way::OneWay, share: 0.25 },
        Turned { angle: -270.0, way: Way::OneWay, share: 0.75 },
        Turned { angle: 90.0, way: Way::BothWays, share: 0.25 },
        Turned { angle: 180.0, way: Way::BothWays, share: 0.5 },
    ];
    let mut faults = Vec::new();
    for about in [About::SketchY, About::Centreline] {
        for turn in &turns {
            let mut bench = Bench::new(&format!("ported-revolve-{about:?}-{}-{:?}", turn.angle, turn.way));
            let sketch = ring_section(&mut bench);
            let axis = match about {
                About::SketchY => RevolveAxis::Sketch(Axis2::Y),
                About::Centreline => {
                    let line = Shape::Line(LineBy {
                        from: Spot::At(Point2 { x: -10.0, y: -5.0 }),
                        to: Spot::At(Point2 { x: -10.0, y: 15.0 }),
                    });
                    RevolveAxis::Line(curves(&bench.draw_as(sketch, line, EntityUse::Construction))[0])
                }
            };
            let spec = revolve(&bench, sketch, axis, turn);
            let want = turn.share * about.whole();
            let came = make(&mut bench, spec);
            if !matches!(&came, Came::Built(held) if (Want { mm3: want, within: WITHIN }).met_by(held.volume)) {
                faults.push(format!("{about:?}, {} deg {:?}: {came:?}, not {want}", turn.angle, turn.way));
                continue;
            }
            let bounds = bench.part_body(bench.part()).map_or(Box3::Empty, |body| body.built.mesh().bounds());
            if !on_its_side(bounds, turn) {
                faults.push(format!("{about:?}, {} deg {:?}: on the wrong side, {bounds:?}", turn.angle, turn.way));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CIRCLE TURNED WHOLE IS A TORUS: a circle of 5 about (30, 0) turned 360 about the Y axis holds 2 pi^2 30 25.
#[test]
fn a_circle_turned_whole_about_an_axis_off_it_is_a_torus() {
    let mut bench = Bench::new("ported-revolve-torus");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2 { x: 30.0, y: 0.0 }, radius: 5.0 });
    let whole = Turned { angle: 360.0, way: Way::OneWay, share: 1.0 };
    let spec = revolve(&bench, sketch, RevolveAxis::Sketch(Axis2::Y), &whole);
    let torus = 2.0 * PI * PI * 30.0 * 25.0;
    let came = make(&mut bench, spec);
    assert!(
        matches!(&came, Came::Built(held) if (Want { mm3: torus, within: WITHIN }).met_by(held.volume)),
        "{came:?}, not {torus}"
    );
}

/// TWO CONTOURS TURNED ARE ONE OPERATION: two squares of 10 in one sketch, standing 10 to 20 and 30 to 40 from its Y
/// axis, turned whole about it lay one node of the timeline holding both rings, pi (400 - 100 + 1600 - 900) 10.
#[test]
fn two_contours_turned_are_one_node_holding_both_rings() {
    let mut bench = Bench::new("ported-revolve-two-contours");
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 15.0, y: 5.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
    bench.rect(sketch, Rect { centre: Point2 { x: 35.0, y: 5.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
    let nodes = bench.doc(|doc| doc.timeline().order().len());
    let turn = Turned { angle: 360.0, way: Way::OneWay, share: 1.0 };
    let spec = revolve(&bench, sketch, RevolveAxis::Sketch(Axis2::Y), &turn);
    let came = make(&mut bench, spec);
    let added = bench.doc(|doc| doc.timeline().order().len()) - nodes;
    let want = PI * (400.0 - 100.0 + 1600.0 - 900.0) * 10.0;
    assert_eq!(added, 1, "two contours turned laid {added} nodes, not one");
    assert!(
        matches!(&came, Came::Built(held) if (Want { mm3: want, within: WITHIN }).met_by(held.volume)),
        "the two rings came to {came:?}, not {want} mm^3"
    );
}

/// One more axis a whole turn is taken about, and the volume Pappus gives: the area of the section, 100, times the way
/// its centre (15, 5) goes round the axis.
struct Whole {
    name: &'static str,
    /// The construction line of the axis, or none for the X axis of the sketch.
    line: Option<LineBy>,
    volume: f64,
}

/// THE SECTION TURNED WHOLE ABOUT EVERY KIND OF AXIS HOLDS ITS VOLUME BY PAPPUS: the ring section about the X axis of
/// its sketch (it stands 0 to 10 from it: a cylinder of R10, 10 long) and about a construction line tilted 45 deg
/// through (-20, 0), which the centre of the section stands 30 / sqrt 2 from and every corner on one side of.
#[test]
fn the_section_turned_whole_about_the_x_axis_or_a_tilted_line_holds_its_volume_by_pappus() {
    let tilted = LineBy { from: Spot::At(Point2 { x: -20.0, y: 0.0 }), to: Spot::At(Point2 { x: 0.0, y: 20.0 }) };
    let rows = [
        Whole { name: "the X axis of the sketch", line: None, volume: PI * 100.0 * 10.0 },
        Whole { name: "a line tilted 45 deg", line: Some(tilted), volume: 100.0 * 2.0 * PI * 30.0 / 2.0_f64.sqrt() },
    ];
    let whole = Turned { angle: 360.0, way: Way::OneWay, share: 1.0 };
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-revolve-whole-{}", row.name));
        let sketch = ring_section(&mut bench);
        let axis = match row.line {
            None => RevolveAxis::Sketch(Axis2::X),
            Some(line) => {
                RevolveAxis::Line(curves(&bench.draw_as(sketch, Shape::Line(line), EntityUse::Construction))[0])
            }
        };
        let spec = revolve(&bench, sketch, axis, &whole);
        let came = make(&mut bench, spec);
        if !matches!(&came, Came::Built(held) if (Want { mm3: row.volume, within: WITHIN }).met_by(held.volume)) {
            faults.push(format!("{}: {came:?}, not {}", row.name, row.volume));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A HALF DISC TURNED WHOLE ABOUT ITS DIAMETER IS A BALL: the arc of R10 from (0, -10) round (10, 0) to (0, 10) closed
/// by its diameter on the Y axis of the sketch, turned 360 about that axis, holds 4/3 pi 1000.
#[test]
fn a_half_disc_turned_whole_about_its_diameter_is_a_ball() {
    let mut bench = Bench::new("ported-revolve-ball");
    let sketch = bench.sketch();
    let arc = bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2::ORIGIN),
            start: Spot::At(Point2 { x: 0.0, y: -10.0 }),
            end: Point2 { x: 0.0, y: 10.0 },
            turning: Turning::CounterClockwise,
        }),
    );
    let ends: Vec<_> = points(&arc)
        .into_iter()
        .filter(|p| bench.sketch_held(sketch).points.get(*p).is_some_and(|q| q.at.x.abs() < 1e-9 && q.at.y.abs() > 9.0))
        .collect();
    assert_eq!(ends.len(), 2, "GUARD: the arc ends on the Y axis at -10 and 10");
    let _diameter = bench.draw(sketch, Shape::Line(LineBy { from: Spot::On(ends[0]), to: Spot::On(ends[1]) }));
    let whole = Turned { angle: 360.0, way: Way::OneWay, share: 1.0 };
    let spec = revolve(&bench, sketch, RevolveAxis::Sketch(Axis2::Y), &whole);
    let ball = 4.0 / 3.0 * PI * 1000.0;
    let came = make(&mut bench, spec);
    assert!(
        matches!(&came, Came::Built(held) if (Want { mm3: ball, within: WITHIN }).met_by(held.volume)),
        "{came:?}, not {ball}"
    );
}
