//! An operation that changed nothing says so and stands red, the body as it was: a cut that reaches no material, a
//! pattern of one copy. An addition across the edge of the body joins it, one piece; an addition touching nothing
//! stands beside it, a solid of its own in the part.
//!
//! The cut of a body by a body standing apart is held by `qymcad-session`
//! `booleans::a_boolean_of_two_bodies_answers_as_the_released_program`.

use qymcad_doc::{
    ArrayAxis, ArrayRow, CircularArrayFeature, Combine, Extent, FeatureKind, Id, LinearArrayFeature, Node, RowStep,
    SketchRec, Target, Value, XyzValues,
};
use qymcad_math::{Point2, Vec3};
use qymcad_ops::{CircleBy, RectBy, Shape, Spot};

use crate::bench::{Bench, Block};
use crate::kit::{Came, contours_of, make, part_holds, prism};

/// A block 40 x 30 x 10 about the origin, standing `up` over the table: its node.
fn block(bench: &mut Bench, up: f64) -> Id<Node> {
    bench.box_primitive(Block {
        size: Vec3 { x: 40.0, y: 30.0, z: 10.0 },
        at: Vec3 { x: 0.0, y: 0.0, z: up },
        combine: Combine::NewBody,
    })
}

/// `shape` drawn on a sketch of the XY plane and pushed 5 up as `combine`.
fn pushed(bench: &mut Bench, shape: Shape, combine: Combine) -> Came {
    let sketch: Id<SketchRec> = bench.sketch();
    bench.draw(sketch, shape);
    let extent = Extent::Length { value: Value::literal(5.0) };
    make(bench, prism(contours_of(bench, sketch), extent, combine))
}

/// A circle of 6 about `(0, y)`.
fn circle(y: f64) -> Shape {
    Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2 { x: 0.0, y }), rim: Point2 { x: 6.0, y } })
}

/// AN ADDITION TOUCHING NOTHING BUILDS A SOLID OF ITS OWN IN THE PART: a disc of 6 pushed 5 up 40 off the block stands
/// beside it, the part holding both, 12000 + 36 pi x 5 = 12565.5 mm^3. Reported behaviour: such an addition was
/// refused, as a part held one body.
#[test]
fn an_addition_touching_nothing_builds_a_solid_of_its_own_in_the_part() {
    let mut bench = Bench::new("ported-apart");
    let _block = block(&mut bench, 0.0);
    let came = pushed(&mut bench, circle(40.0), Combine::Add(Target::PartBody));
    let wanted = 12_000.0 + 36.0 * std::f64::consts::PI * 5.0;
    let held = part_holds(&bench);
    assert!(
        // the meshes are read: a disc of 6 laid as a polygon within the sag stands about 1.5 mm^3 under its circle
        matches!(came, Came::Built(_)) && held.bodies >= 1 && (held.volume - wanted).abs() < 3.0,
        "an addition 40 off the block: {came:?}, the part holds {held:?}, wanted {wanted:.1} mm^3"
    );
}

#[test]
fn an_addition_across_the_edge_joins_the_block_in_one_piece() {
    let mut bench = Bench::new("ported-refused-across");
    let _block = block(&mut bench, 0.0);
    let came = pushed(&mut bench, circle(15.0), Combine::Add(Target::PartBody));
    assert!(matches!(&came, Came::Built(held) if held.bodies == 1 && held.volume > 12_000.0), "{came:?}");
}

#[test]
fn a_cut_reaching_no_material_is_refused_and_the_body_kept() {
    let mut bench = Bench::new("ported-refused-cut");
    // the block stands from 10 to 20; the square on the table is cut 5 up, short of it
    let _block = block(&mut bench, 10.0);
    let square = Shape::Rect(RectBy::Corners {
        first: Spot::At(Point2 { x: -5.0, y: -5.0 }),
        opposite: Point2 { x: 5.0, y: 5.0 },
    });
    let came = pushed(&mut bench, square, Combine::Cut(Target::PartBody));
    assert!(matches!(came, Came::Refused(_)), "a cut short of the block: {came:?}");
    let held = part_holds(&bench);
    assert!((held.volume - 12_000.0).abs() < 1.0, "the block after the refused cut: {held:?}");
}

/// A row of `count` copies 50 apart along X.
fn row(count: f64) -> ArrayRow {
    ArrayRow {
        count: Value::literal(count),
        step: RowStep::Vector(XyzValues { x: Value::literal(50.0), y: Value::literal(0.0), z: Value::literal(0.0) }),
    }
}

#[test]
fn a_linear_or_a_circular_pattern_of_one_copy_is_refused_in_words() {
    let mut bench = Bench::new("ported-refused-one-copy");
    let source = block(&mut bench, 0.0);
    let linear = make(
        &mut bench,
        FeatureKind::LinearArray(LinearArrayFeature {
            keeps: qymcad_doc::ArrayKeeps::United,
            features: Vec::new(),
            source: Bench::body_ref(source),
            first: row(1.0),
            second: row(1.0),
            third: row(1.0),
        }),
    );
    assert!(matches!(linear, Came::Refused(_)), "a linear pattern of one: {linear:?}");
    let circular = make(
        &mut bench,
        FeatureKind::CircularArray(CircularArrayFeature {
            keeps: qymcad_doc::ArrayKeeps::United,
            features: Vec::new(),
            source: Bench::body_ref(source),
            count: Value::literal(1.0),
            angle: Value::literal(360.0),
            axis: ArrayAxis::Part(qymcad_doc::Axis3::Z),
        }),
    );
    assert!(matches!(circular, Came::Refused(_)), "a circular pattern of one: {circular:?}");
}
