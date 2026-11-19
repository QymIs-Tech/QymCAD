//! A WALL OF A PIECE OF A CURVE IS NAMED BY WHAT CUT IT OFF: an arch of a spline over a base line, an upright from the
//! middle of the base ending on the node of the spline at its top, both halves pushed up. The spline gives two walls;
//! the one of its piece past the node is named after the upright that cut it off, the one holding the start of the
//! spline after nothing.

use qymcad_doc::{Combine, Extent, SplineEnds, Target, Value};
use qymcad_kernel_port::NameSource;
use qymcad_math::Point2;
use qymcad_ops::{LineBy, Shape, SplineBy, Spot};
use qymcad_rebuild::BodyKey;

use crate::bench::{Bench, curves};

#[test]
fn the_wall_of_a_piece_of_a_spline_is_named_by_the_curve_that_cut_it_off() {
    let mut bench = Bench::new("cut-pieces");
    let sketch = bench.sketch();
    let start = Point2 { x: 0.0, y: 0.0 };
    let top = Point2 { x: 50.0, y: 20.0 };
    let end = Point2 { x: 100.0, y: 0.0 };
    let nodes = vec![Spot::At(start), Spot::At(top), Spot::At(end)];
    let spline = curves(&bench.draw(sketch, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Open })))[0];
    let _base = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(start), to: Spot::At(end) }));
    let foot = Point2 { x: 50.0, y: 0.0 };
    let upright = curves(&bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(foot), to: Spot::At(top) })))[0];
    let node = bench.prism(sketch, Extent::Length { value: Value::literal(5.0) }, Combine::Add(Target::PartBody));
    bench.settle();
    let derived = bench.derived();
    let names = derived.names();
    let body = bench.body(node);
    let mut after_node = Vec::new();
    let mut before_node = Vec::new();
    for face in body.built.faces() {
        let Some(name) = names.face_name(face.name) else { continue };
        if name.source != (NameSource::Entity { entity: spline.key() }) {
            continue;
        }
        let Some(seen) = derived.seen_place(BodyKey::own(node), face.name) else { continue };
        let cut = name.cut.map(|c| c.source);
        if seen.at.x > 50.0 { after_node.push(cut) } else { before_node.push(cut) }
    }
    let by_upright = Some(NameSource::Entity { entity: upright.key() });
    assert_eq!(before_node, vec![None], "the wall of the piece holding the start of the spline: {before_node:?}");
    assert_eq!(
        after_node,
        vec![by_upright],
        "the wall of the piece past the node is not named by the upright: {after_node:?}"
    );
}
