//! An arc of an ellipse whose start and end fall on one eccentric angle is laid by the rule the document reads its arcs
//! by (`Sweep::between`): ends closer than a direction make a whole turn, never an arc of no length.

use qymcad_doc::EntityKind;
use qymcad_math::Point2;
use qymcad_ops::{EllipseArcBy, EllipseBy, Shape, Spot};

use crate::bench::{Bench, curves};

/// An ellipse of semi-axes 10 and 5 about the origin, its arc started at (10, 0) and ended at (20, 0): two places on
/// one ray from the centre, so one eccentric angle. The arc is the whole ellipse, as the document reads an arc closed
/// on itself; before, it was laid with a sweep of zero, its two ends one point.
#[test]
fn an_ellipse_arc_ended_on_its_start_angle_is_the_whole_ellipse() {
    let mut bench = Bench::new("ellipse-arc-whole");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let by = EllipseArcBy {
        ellipse: EllipseBy { centre: Spot::At(p(0.0, 0.0)), major: p(10.0, 0.0), through: p(0.0, 5.0) },
        start: p(10.0, 0.0),
        end: p(20.0, 0.0),
    };
    let made = curves(&bench.draw(sketch, Shape::EllipseArc(by)));
    let kinds: Vec<EntityKind> = bench.doc(|doc| {
        let held = doc.sketch(sketch).expect("the sketch");
        made.iter().filter_map(|id| held.entities.get(*id)).map(|e| e.kind.clone()).collect()
    });
    assert!(
        matches!(kinds.as_slice(), [EntityKind::Ellipse { span: None, .. }]),
        "one whole ellipse, not an arc of no length: {kinds:?}"
    );
}
