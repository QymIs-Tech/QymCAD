//! The walls of an extrusion left on one plane by collinear curves are one face, named as the released program named
//! it: after the first of the curves by their order in the sketch, wherever the loop of the region starts. A document
//! it saved holds that name in the picks of the nodes after.

use qymcad_doc::{AnyId, EntityRec, Id, SketchRec};
use qymcad_kernel_port::NameSource;
use qymcad_math::Point2;
use qymcad_ops::{DrawShape, LineBy, OpRequest, Shape, SketchOp, Spot, Ties};
use qymcad_rebuild::BodyKey;

use crate::bench::Bench;

/// The line `run` drawn in `sketch`.
fn line(bench: &mut Bench, sketch: Id<SketchRec>, run: LineBy) -> Id<EntityRec> {
    let shape = Shape::Line(run);
    let draw = DrawShape { sketch, shape, usage: qymcad_doc::EntityUse::Geometry, ties: Ties::None, under: Vec::new() };
    let made = bench.run(&OpRequest::Sketch(SketchOp::Draw(draw)));
    made.iter().find_map(|id| if let AnyId::Entity(e) = id { Some(*e) } else { None }).expect("a line made")
}

/// Which of the two halves of the top edge is drawn first.
#[derive(Clone, Copy, Debug)]
enum TopFirst {
    /// The right half.
    Right,
    /// The left half.
    Left,
}

/// The entity the top wall of a 20 x 10 plate is named after, its top edge drawn as two collinear halves, and the
/// smaller of the ids of the halves.
struct Top {
    named: Option<u64>,
    first: u64,
}

/// The plate drawn with `first` of the top halves drawn first, extruded and built.
fn plate(first: TopFirst) -> Top {
    let mut bench = Bench::new(&format!("walls-{first:?}"));
    let sketch = bench.sketch();
    let at = |x: f64, y: f64| Spot::At(Point2 { x, y });
    let _bottom = line(&mut bench, sketch, LineBy { from: at(0.0, 0.0), to: at(20.0, 0.0) });
    let _right = line(&mut bench, sketch, LineBy { from: at(20.0, 0.0), to: at(20.0, 10.0) });
    let halves = match first {
        TopFirst::Right => {
            let right = line(&mut bench, sketch, LineBy { from: at(20.0, 10.0), to: at(10.0, 10.0) });
            [right, line(&mut bench, sketch, LineBy { from: at(10.0, 10.0), to: at(0.0, 10.0) })]
        }
        TopFirst::Left => {
            let left = line(&mut bench, sketch, LineBy { from: at(10.0, 10.0), to: at(0.0, 10.0) });
            [left, line(&mut bench, sketch, LineBy { from: at(20.0, 10.0), to: at(10.0, 10.0) })]
        }
    };
    let _left = line(&mut bench, sketch, LineBy { from: at(0.0, 10.0), to: at(0.0, 0.0) });
    let node = bench.extrude(sketch, 5.0);
    bench.settle();
    let read = bench.session.read();
    let derived = read.derived();
    let body = derived.body(BodyKey::own(node)).expect("the plate is built");
    let top = body.built.faces().iter().find(|f| f.face.normal().is_some_and(|n| n.get().y > 0.99));
    let named = top.and_then(|f| derived.names().face_name(f.name)).and_then(|n| match n.source {
        NameSource::Entity { entity } => Some(entity.bits()),
        NameSource::Index { .. } | NameSource::Alone | NameSource::Name { .. } | NameSource::Place { .. } => None,
    });
    Top { named, first: halves.iter().map(|h| h.raw()).min().unwrap_or(0) }
}

#[test]
fn a_wall_of_collinear_curves_is_named_after_the_first_curve_drawn() {
    let mut wrong = Vec::new();
    for first in [TopFirst::Right, TopFirst::Left] {
        let top = plate(first);
        if top.named != Some(top.first) {
            wrong
                .push(format!("{first:?} drawn first: the top wall is named after {:?}, not {}", top.named, top.first));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
