//! An extrusion up to a face of another body of the part ends on that face: the face is read on the body it is of, not
//! only on the body the extrusion works on.

use qymcad_doc::{Combine, Crossing, Extent, Target, Value};
use qymcad_math::{Point2, Vec2};

use crate::bench::{Bench, Rect, UP};

/// AN EXTRUSION UP TO A FACE OF ANOTHER BODY ENDS ON IT: the block 40 x 30 x 10 about the origin as the body of the
/// part, a column 10 x 10 x 25 beside it (x 30 to 40, a body of its own), and a square 4 x 4 on XY inside the block
/// added to the block up to the top of the column (z = 25): the block grows by the square's 15 above the block, 12000 +
/// 16 x 15 = 12240 mm^3. Read on the body worked on alone, the top of the column was not found and the extrusion
/// refused.
#[test]
fn an_extrusion_up_to_a_face_of_another_body_ends_on_it() {
    let mut bench = Bench::new("rebuild-up-to-another-body");
    let block = bench.block(qymcad_math::Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let beside = bench.sketch();
    bench.rect(beside, Rect { centre: Point2 { x: 35.0, y: 0.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
    let column = bench.prism(beside, Extent::Length { value: Value::literal(25.0) }, Combine::NewBody);
    bench.settle();
    let top = bench.face_ref(column, bench.face_towards(column, UP));
    let square = bench.sketch();
    bench.rect(square, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 2.0, y: 2.0 } });
    let onto = Combine::Add(Target::Piece(Bench::body_ref(block)));
    let to_top = Extent::ToFace { body: top.body, face: top.face, side: None, crossing: Crossing::First };
    let up = bench.prism(square, to_top, onto);
    bench.settle();
    let grown = bench.derived().node(up).is_some_and(|node| matches!(node.outcome, qymcad_rebuild::NodeOutcome::Built));
    let volume = grown.then(|| bench.body(up).built.mesh().volume());
    assert!(volume.is_some_and(|v| (v - 12240.0).abs() < 0.5), "the block grown up to the column holds {volume:?}");
}
