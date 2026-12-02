//! Features about datums and over the bodies of a part: a square revolved 270 deg about a datum axis beyond it holds
//! what Pappus says, and the axis deleted leaves the revolve red; a cylinder mirrored about a datum plane stands its
//! image as far beyond the plane, and the plane deleted the mirror says it is gone and the part stands as its source,
//! the cylinder alone; an array of three rows makes the whole grid out to its far corner; a second extrude joined into
//! the body is a node of its own and no join beside it, and a boolean of the pieces of a split is a node of its own
//! beside the split; a split whose datum plane is deleted says the plane is gone; two parts keep a body each.

use core::f64::consts::PI;

use qymcad_doc::{
    AnyId, AxisDef, BodyBooleanFeature, BodyOp, BodyRef, BodySlot, Combine, FeatureKind, FeaturePlane, ItemRef,
    LinearArrayFeature, MirrorFeature, MirrorKeeps, PlaneDef, PrimitiveFeature, PrimitiveShape, RefusalPlace,
    RevolveAxis, RevolveFeature, SplitBodyFeature, Turn, Value, Way,
};
use qymcad_kernel_port::PieceCount;
use qymcad_math::{Placement, Point3, Unit3, Vec3};
use qymcad_ops::{Cascade, DatumShape, PlaneShape, delete_request};
use qymcad_rebuild::{NodeOutcome, RebuildRefusal};

use crate::bench::{Bench, Rect, datum};
use crate::kit::{Came, Held, WITHIN, contours_of, made_node, make, prism, refusal_of, xyz};

/// The id of what a step made of the kind `pick` finds.
fn made_of<T>(made: &[AnyId], pick: fn(&AnyId) -> Option<T>) -> T {
    made.iter().find_map(pick).expect("the record made")
}

#[test]
fn a_square_revolved_about_a_datum_axis_holds_what_pappus_says_and_the_axis_deleted_leaves_it_red() {
    let mut bench = Bench::new("ported-revolve-datum-axis");
    let sketch = bench.sketch();
    bench.rect(
        sketch,
        Rect { centre: qymcad_math::Point2 { x: 5.0, y: 5.0 }, half: qymcad_math::Vec2 { x: 5.0, y: 5.0 } },
    );
    let axis_def = AxisDef::Manual {
        origin: Box::new(xyz(Point3 { x: -3.0, y: 0.0, z: 0.0 })),
        direction: Box::new(xyz(Point3 { x: 0.0, y: 1.0, z: 0.0 })),
    };
    let made = bench.run(&datum(&bench, DatumShape::Axis(axis_def)));
    let axis = made_of(&made, |id| if let AnyId::Axis(a) = id { Some(*a) } else { None });
    let spec = FeatureKind::Revolve(RevolveFeature {
        profiles: contours_of(&bench, sketch),
        axis: RevolveAxis::Datum(axis),
        turn: Turn { angle: Value::literal(270.0), way: Way::OneWay },
        combine: Combine::NewBody,
        faces: Vec::new(),
    });
    let came = make(&mut bench, spec);
    // the square of 100 mm^2, its centre 8 from the axis, carried three quarters of a turn
    let pappus = 100.0 * 8.0 * 1.5 * PI;
    assert!(
        matches!(&came, Came::Built(held) if (held.volume - pappus).abs() < WITHIN.share * pappus),
        "the revolve about the datum axis holds {came:?}, not {pappus}"
    );
    let node = bench.derived().nodes().keys().copied().max().expect("the revolve");
    let gone = delete_request(bench.session.read().doc(), &[ItemRef::Record(AnyId::Axis(axis))], Cascade::Alone)
        .expect("a delete of the axis");
    let _deleted = bench.run(&gone);
    bench.settle();
    assert!(
        matches!(bench.state(node), Some(NodeOutcome::Failed { .. })),
        "the axis it turned about deleted, the revolve stands {:?}",
        bench.state(node)
    );
}

/// A cylinder of radius 5 and height 10 standing at `at`.
fn rod(bench: &mut Bench, at: Vec3) -> qymcad_doc::Id<qymcad_doc::Node> {
    made_node(
        bench,
        FeatureKind::Primitive(PrimitiveFeature {
            shape: PrimitiveShape::Cylinder { radius: Value::literal(5.0), height: Value::literal(10.0) },
            placement: Placement::shift(at),
            combine: Combine::NewBody,
        }),
    )
}

/// The volume of a cylinder of radius 5 and height 10.
const ROD: f64 = 250.0 * PI;

#[test]
fn a_cylinder_mirrored_about_a_datum_plane_stands_its_image_as_far_beyond() {
    let mut bench = Bench::new("ported-mirror-datum-plane");
    let source = rod(&mut bench, Vec3::ZERO);
    let plane = PlaneDef::Manual { origin: Point3 { x: 10.0, y: 0.0, z: 0.0 }, normal: Unit3::X };
    let made = bench.run(&datum(&bench, DatumShape::Plane(PlaneShape { def: plane, turn: Value::literal(0.0) })));
    let plane = made_of(&made, |id| if let AnyId::Plane(p) = id { Some(*p) } else { None });
    let spec = FeatureKind::Mirror(MirrorFeature {
        source: Bench::body_ref(source),
        features: Vec::new(),
        plane: FeaturePlane::Datum(plane),
        keeps: MirrorKeeps::Both,
    });
    let came = make(&mut bench, spec);
    assert!(
        matches!(&came, Came::Built(held) if (held.volume - 2.0 * ROD).abs() < WITHIN.share * ROD),
        "the mirror holds {came:?}, not two cylinders"
    );
    let reach = bench.part_body(bench.part()).map(|body| body.built.mesh().bounds());
    let far = match reach {
        Some(qymcad_math::Box3::Spanned(span)) => Some(span.max.x),
        Some(qymcad_math::Box3::Empty) | None => None,
    };
    assert!(
        far.is_some_and(|x| (x - 25.0).abs() < 1e-3),
        "the image reaches x = {far:?}, not 25 beyond the plane at 10"
    );
    let mirror = bench.derived().nodes().keys().copied().max().expect("the mirror");
    let gone = delete_request(bench.session.read().doc(), &[ItemRef::Record(AnyId::Plane(plane))], Cascade::Alone)
        .expect("a delete of the plane");
    let _deleted = bench.run(&gone);
    bench.settle();
    let said = refusal_of(&bench, mirror);
    let lost = RebuildRefusal::InputGone { input: AnyId::Plane(plane) }.at(RefusalPlace::Record(AnyId::Plane(plane)));
    assert_eq!(said, Some(lost), "the plane of the mirror deleted, the mirror says {said:?}");
    let reach = bench.part_body(bench.part()).map(|body| body.built.mesh().bounds());
    let left = match reach {
        Some(qymcad_math::Box3::Spanned(span)) => Some(span),
        Some(qymcad_math::Box3::Empty) | None => None,
    };
    // the mirror refused passes its source on, as every refused node whose kind passes its source does: the part
    // stands as a rebuild from nothing makes it, the cylinder alone from -5 to 5
    assert!(
        left.is_some_and(|span| (span.max.x - 5.0).abs() < 1e-3 && (span.min.x + 5.0).abs() < 1e-3),
        "the part does not stand as its source, the cylinder alone from -5 to 5: {left:?}"
    );
}

#[test]
fn an_array_of_three_rows_makes_the_whole_grid_out_to_its_far_corner() {
    let mut bench = Bench::new("ported-array-grid3");
    let source = rod(&mut bench, Vec3::ZERO);
    let row = |count: f64, step: Vec3| qymcad_doc::ArrayRow {
        count: Value::literal(count),
        step: qymcad_doc::RowStep::Vector(xyz(Point3::from_vec(step))),
    };
    let spec = FeatureKind::LinearArray(LinearArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: Vec::new(),
        source: Bench::body_ref(source),
        first: row(2.0, Vec3 { x: 20.0, y: 0.0, z: 0.0 }),
        second: row(3.0, Vec3 { x: 0.0, y: 25.0, z: 0.0 }),
        third: row(2.0, Vec3 { x: 0.0, y: 0.0, z: 30.0 }),
    });
    let came = make(&mut bench, spec);
    assert!(
        matches!(&came, Came::Built(held) if (held.volume - 12.0 * ROD).abs() < WITHIN.share * 12.0 * ROD),
        "a grid of 2 x 3 x 2 holds {came:?}, not twelve cylinders"
    );
    let reach = bench.part_body(bench.part()).map(|body| body.built.mesh().bounds());
    let corner = match reach {
        Some(qymcad_math::Box3::Spanned(span)) => Some(span.max),
        Some(qymcad_math::Box3::Empty) | None => None,
    };
    let want = Point3 { x: 25.0, y: 55.0, z: 40.0 };
    let near = |c: Point3| c.distance(want) < crate::kit::ROUND_ON_MESH;
    assert!(corner.is_some_and(near), "the far corner of the grid stands at {corner:?}");
}

/// The nodes of the timeline of the bench's part, by what kind they are.
fn kinds(bench: &Bench) -> Vec<String> {
    bench.doc(|doc| doc.timeline().in_order().map(|n| format!("{:?}", n.kind.code())).collect())
}

#[test]
fn a_join_is_no_node_beside_the_feature_and_a_boolean_after_a_split_is_a_node_of_its_own() {
    let mut bench = Bench::new("ported-rows");
    let _first = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let second = bench.box_primitive(crate::bench::Block {
        size: Vec3 { x: 20.0, y: 20.0, z: 10.0 },
        at: Vec3 { x: 5.0, y: 0.0, z: 0.0 },
        combine: Combine::Add(qymcad_doc::Target::PartBody),
    });
    let joined = kinds(&bench);
    let booleans = |kinds: &[String]| kinds.iter().filter(|k| k.contains("BodyBoolean")).count();
    assert_eq!(booleans(&joined), 0, "the second body joined into the first made a join of its own: {joined:?}");
    let split = made_node(
        &mut bench,
        FeatureKind::SplitBody(SplitBodyFeature {
            source: Bench::body_ref(second),
            plane: FeaturePlane::World(qymcad_doc::BasePlane::Xy),
            offset: Value::literal(5.0),
            pieces: PieceCount::of(2),
            dropped: Vec::new(),
        }),
    );
    let piece = |index: u32| BodyRef { node: split, slot: BodySlot { index } };
    let came = make(
        &mut bench,
        FeatureKind::BodyBoolean(BodyBooleanFeature {
            base: piece(0),
            tool: piece(1),
            op: BodyOp::Union,
            met: qymcad_doc::ToolMet::InPart,
        }),
    );
    let after = kinds(&bench);
    assert!(matches!(came, Came::Built(Held { bodies: 1, .. })), "the pieces joined again: {came:?}");
    assert_eq!(after.len(), joined.len() + 2, "the split and the boolean are not two nodes of their own: {after:?}");
    assert_eq!(booleans(&after), 1, "the boolean of the pieces is no node of its own: {after:?}");
    assert!(after.last().is_some_and(|k| k.contains("BodyBoolean")), "the last node is {after:?}");
}

#[test]
fn two_parts_keep_a_body_each() {
    let mut bench = Bench::new("ported-two-parts");
    let first = bench.part();
    let _one = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let second = bench.new_part(Placement::shift(Vec3 { x: 50.0, y: 0.0, z: 0.0 }));
    let _other = bench.block_in(second, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    bench.in_root();
    bench.settle();
    let bodies_of = |part| {
        bench.session.read().derived().bodies().values().filter(|b| b.owner == part && b.consumed_by.is_none()).count()
    };
    assert_eq!(bodies_of(first), 1, "the first part holds one body");
    assert_eq!(bodies_of(second), 1, "the second part holds one body of its own");
}

/// How the three bosses of a plate are laid.
#[derive(Clone, Copy, Debug)]
enum Laying {
    /// By one node of the three profiles.
    OneNode,
    /// By a node each.
    NodeEach,
}

/// What a plate with three bosses holds: its volume, its bodies and the edges of its body.
struct Bossed {
    held: Held,
    edges: usize,
}

/// The profiles of `sketch` added 10 up into the body of the part.
fn boss_up(bench: &mut Bench, sketch: qymcad_doc::Id<qymcad_doc::SketchRec>) {
    let extent = qymcad_doc::Extent::Length { value: Value::literal(10.0) };
    let _boss = made_node(bench, prism(contours_of(bench, sketch), extent, Combine::Add(qymcad_doc::Target::PartBody)));
}

/// A plate 40 x 40 x 5 with three bosses 5 x 10 pushed 10 up from the table, standing 5 above it, laid as `laying` says.
fn bossed(laying: Laying) -> Bossed {
    let mut bench = Bench::new(&format!("ported-bosses-{laying:?}"));
    let _plate = bench.box_primitive(crate::bench::Block {
        size: Vec3 { x: 40.0, y: 40.0, z: 5.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    // the plate stands on XY about the origin, -20..20 each way: the bosses at 4, 16 and 28 from its left edge
    let boss = |x: f64| Rect {
        centre: qymcad_math::Point2 { x: x + 2.5 - 20.0, y: 9.0 },
        half: qymcad_math::Vec2 { x: 2.5, y: 5.0 },
    };
    let shared = bench.sketch();
    for x in [4.0, 16.0, 28.0] {
        match laying {
            Laying::OneNode => bench.rect(shared, boss(x)),
            Laying::NodeEach => {
                let own = bench.sketch();
                bench.rect(own, boss(x));
                boss_up(&mut bench, own);
            }
        }
    }
    if matches!(laying, Laying::OneNode) {
        boss_up(&mut bench, shared);
    }
    let edges = bench.part_body(bench.part()).map_or(0, |b| b.built.edges().len());
    Bossed { held: crate::kit::part_holds(&bench), edges }
}

/// BOSSES OF ONE NODE ARE THE BOSSES OF A NODE EACH, NO DIRTIER: three bosses laid on a plate by one node of three
/// profiles hold what three nodes one after another hold, in one sound body of no more edges.
#[test]
fn bosses_of_one_node_are_the_bosses_of_a_node_each_no_dirtier() {
    let one = bossed(Laying::OneNode);
    let each = bossed(Laying::NodeEach);
    let want = 40.0 * 40.0 * 5.0 + 3.0 * 5.0 * 10.0 * 5.0;
    assert_eq!(one.held.bodies, 1, "the bosses of one node are {} bodies", one.held.bodies);
    assert!((one.held.volume - want).abs() < 1e-3, "one node holds {}, not {want}", one.held.volume);
    assert!(
        (one.held.volume - each.held.volume).abs() < 1e-3,
        "one node {} and a node each {}",
        one.held.volume,
        each.held.volume
    );
    assert!(one.edges <= each.edges, "one node leaves {} edges, a node each {}", one.edges, each.edges);
}

/// THREE FEATURES OF MATERIAL ARE STILL ONE BODY: a block pushed up, a cylinder added on it and another block pushed up
/// on top leave the part one body.
#[test]
fn three_features_of_material_are_still_one_body() {
    let mut bench = Bench::new("ported-three-into-one");
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
    let _rod = made_node(
        &mut bench,
        FeatureKind::Primitive(PrimitiveFeature {
            shape: PrimitiveShape::Cylinder { radius: Value::literal(3.0), height: Value::literal(6.0) },
            placement: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 5.0 }),
            combine: Combine::Add(qymcad_doc::Target::PartBody),
        }),
    );
    let _top = bench.box_primitive(crate::bench::Block {
        size: Vec3 { x: 4.0, y: 4.0, z: 2.0 },
        at: Vec3 { x: -2.0, y: -2.0, z: 11.0 },
        combine: Combine::Add(qymcad_doc::Target::PartBody),
    });
    let held = crate::kit::part_holds(&bench);
    assert_eq!(held.bodies, 1, "three features of material left {} bodies", held.bodies);
}

#[test]
fn a_split_whose_datum_plane_is_deleted_says_the_plane_is_gone() {
    let mut bench = Bench::new("ported-split-datum-gone");
    let source = rod(&mut bench, Vec3::ZERO);
    let plane = PlaneDef::Manual { origin: Point3 { x: 0.0, y: 0.0, z: 4.0 }, normal: Unit3::Z };
    let made = bench.run(&datum(&bench, DatumShape::Plane(PlaneShape { def: plane, turn: Value::literal(0.0) })));
    let plane = made_of(&made, |id| if let AnyId::Plane(p) = id { Some(*p) } else { None });
    let split = made_node(
        &mut bench,
        FeatureKind::SplitBody(SplitBodyFeature {
            source: Bench::body_ref(source),
            plane: FeaturePlane::Datum(plane),
            offset: Value::literal(0.0),
            pieces: PieceCount::of(2),
            dropped: Vec::new(),
        }),
    );
    bench.settle();
    assert!(
        matches!(bench.state(split), Some(NodeOutcome::Built)),
        "GUARD: the split about the datum plane stands {:?}",
        bench.state(split)
    );
    let gone = delete_request(bench.session.read().doc(), &[ItemRef::Record(AnyId::Plane(plane))], Cascade::Alone)
        .expect("a delete of the plane");
    let _deleted = bench.run(&gone);
    bench.settle();
    let said = refusal_of(&bench, split);
    let lost = RebuildRefusal::InputGone { input: AnyId::Plane(plane) }.at(RefusalPlace::Record(AnyId::Plane(plane)));
    assert_eq!(said, Some(lost), "the cutting plane deleted, the split says {said:?}");
}
