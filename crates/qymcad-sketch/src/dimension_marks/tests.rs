//! The leader of a radius laid by the view runs through the middle of its arc.

use qymcad_curve2::Ends2;
use qymcad_doc::{
    ArcPoints, AutoName, BasePlane, EntityKind, EntityRec, EntityUse, FrameShift, IdAlloc, Name, NameKind, SketchFrame,
    SketchPlane, SketchPointRec, SketchRec, Store, StoreEdit, Turning,
};
use qymcad_math::Point2;

use qymcad_doc::{DimLabel, LabelAlong, LabelStand};

use super::led_through_the_arc;

/// An arc of radius 10 about the origin between `ends` the way `turning` runs, and the way its middle lies.
struct Case {
    name: &'static str,
    ends: Ends2,
    turning: Turning,
    middle: Point2,
}

/// A sketch holding one arc, and its centre.
struct OneArc {
    sketch: SketchRec,
    centre: qymcad_doc::Id<SketchPointRec>,
}

/// A sketch on XY holding the arc of `case` alone.
fn sketch_of(case: &Case) -> OneArc {
    let mut ids = IdAlloc::past(1, None);
    let mut points = Store::default();
    let mut point = |at: Point2| {
        let id = ids.fresh();
        StoreEdit::over(&mut points).insert(SketchPointRec::drawn(id, at)).expect("a point");
        id
    };
    let centre = point(Point2::ORIGIN);
    let arc = ArcPoints { centre, start: point(case.ends.start), end: point(case.ends.end), turning: case.turning };
    let frame = SketchFrame {
        anchor: point(Point2::ORIGIN),
        origin: point(Point2::ORIGIN),
        x_guide: point(Point2 { x: 1.0, y: 0.0 }),
        y_guide: point(Point2 { x: 0.0, y: 1.0 }),
        shift: FrameShift::Projected,
        seat: qymcad_math::SeatRule::PositiveAxes,
    };
    let mut entities = Store::default();
    let kind = EntityKind::Arc(arc);
    StoreEdit::over(&mut entities)
        .insert(EntityRec { id: ids.fresh(), kind, usage: EntityUse::Geometry })
        .expect("an arc");
    let sketch = SketchRec {
        id: ids.fresh(),
        name: Name::Auto(AutoName { kind: NameKind::Sketch, ordinal: 1 }),
        plane: SketchPlane::World(BasePlane::Xy),
        frame,
        source: None,
        points,
        entities,
        constraints: Store::default(),
        figures: Store::default(),
        patterns: Store::default(),
        texts: Store::default(),
        notes: Store::default(),
        projections: Store::default(),
        offsets: Store::default(),
        contours: Store::default(),
        remembered: qymcad_doc::RememberedRegions::default(),
    };
    OneArc { sketch, centre }
}

/// THE RADIUS OF AN ARC IS LED TO THE ARC: placed by the view, the leader runs through the middle of the arc as it
/// runs - below its centre, above it, and over more than half a turn.
#[test]
fn the_radius_of_an_arc_is_led_through_its_middle() {
    let h = core::f64::consts::FRAC_1_SQRT_2;
    let p = |x: f64, y: f64| Point2 { x, y };
    let cases = [
        Case {
            name: "the lower half",
            ends: Ends2 { start: p(-10.0, 0.0), end: p(10.0, 0.0) },
            turning: Turning::CounterClockwise,
            middle: p(0.0, -1.0),
        },
        Case {
            name: "the upper half",
            ends: Ends2 { start: p(10.0, 0.0), end: p(-10.0, 0.0) },
            turning: Turning::CounterClockwise,
            middle: p(0.0, 1.0),
        },
        Case {
            name: "three quarters counter-clockwise",
            ends: Ends2 { start: p(10.0, 0.0), end: p(0.0, -10.0) },
            turning: Turning::CounterClockwise,
            middle: p(-h, h),
        },
        Case {
            name: "three quarters clockwise",
            ends: Ends2 { start: p(10.0, 0.0), end: p(0.0, 10.0) },
            turning: Turning::Clockwise,
            middle: p(-h, -h),
        },
    ];
    let mut faults = Vec::new();
    for case in &cases {
        let OneArc { sketch, centre } = sketch_of(case);
        let free = DimLabel { stand: LabelStand::Default, along: LabelAlong::Default };
        let LabelStand::Toward(turn) = led_through_the_arc(&sketch, centre, free).stand else {
            faults.push(format!("{}: the leader is not turned to the arc", case.name));
            continue;
        };
        let along = turn.cos() * case.middle.x + turn.sin() * case.middle.y;
        if along < 0.999 {
            faults.push(format!("{}: led at {:.1} deg, the middle at {:?}", case.name, turn.to_degrees(), case.middle));
        }
    }
    assert!(faults.is_empty(), "the radius of an arc:\n{}", faults.join("\n"));
}
