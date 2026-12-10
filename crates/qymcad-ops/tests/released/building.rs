//! How a feature is built from its numbers: a square cut up from the bottom of a cube through its top leaves a hole
//! through, no cap at either end, and a boss on its top adds its volume; a chamfer of one distance, of two distances,
//! their order flipped by the face they are measured from, and of a distance and an angle take what their sizes
//! say, and a parameter they read rebuilds them; a shell and two arrays each stand on the body before and use it up,
//! and the block they start from made bigger rebuilds the chain; a cut of a length goes symmetric about its plane, or
//! to each side by its own length, or through all one way or both.

use core::f64::consts::PI;

use qymcad_doc::{
    ArrayAxis, BasePlane, ChamferFeature, ChamferReference, ChamferSize, CircularArrayFeature, Combine, Extent,
    FaceOfPair, FeatureKind, LinearArrayFeature, OffsetBase, PrimitiveFeature, PrimitiveShape, ShellFeature, ShellSide,
    Sides, Target, TopoRef, Value, XyzValues,
};
use qymcad_math::{Placement, Point2, Vec2};
use qymcad_ops::SketchSeat;

use crate::bench::{Bench, Rect, UP, datum, plane_from, plane_made};
use crate::kit::{
    Came, WITHIN, contours_of, cube, face_facing, made_node, make, part_exact_volume, part_holds, prism, written,
};

/// A square of 4 about the middle of the cube's foot print, in `sketch`.
fn middle_square(bench: &mut Bench, sketch: qymcad_doc::Id<qymcad_doc::SketchRec>) {
    bench.rect(sketch, Rect { centre: Point2 { x: 0.0, y: 0.0 }, half: Vec2 { x: 2.0, y: 2.0 } });
}

/// A sketch on a plane `height` above the XY plane.
fn sketch_at(bench: &mut Bench, height: f64) -> qymcad_doc::Id<qymcad_doc::SketchRec> {
    let made = bench.run(&datum(bench, plane_from(OffsetBase::World(BasePlane::Xy), height)));
    bench.sketch_on(SketchSeat::Datum(plane_made(&made).expect("a plane")))
}

#[test]
fn a_cut_through_leaves_no_cap_and_a_boss_adds_its_volume() {
    let mut bench = Bench::new("ported-cut-through");
    let _cube = cube(&mut bench);
    let foot = bench.sketch();
    middle_square(&mut bench, foot);
    let length = Extent::Length { value: Value::literal(20.0) };
    let spec = prism(contours_of(&bench, foot), length, Combine::Cut(Target::PartBody));
    let came = make(&mut bench, spec);
    // the cube's six faces and the four walls of the hole: a cap left at an end would be an eleventh
    assert!(
        matches!(&came, Came::Built(held) if held.faces == 10 && (held.volume - (8_000.0 - 16.0 * 20.0)).abs() < 1e-3),
        "the cut up through the cube: {came:?}, not a hole through of 10 faces and 7 680 mm^3"
    );
    let top = sketch_at(&mut bench, 20.0);
    bench.rect(top, Rect { centre: Point2 { x: 6.0, y: 6.0 }, half: Vec2 { x: 2.0, y: 2.0 } });
    let up = Extent::Length { value: Value::literal(5.0) };
    let spec = prism(contours_of(&bench, top), up, Combine::Add(Target::PartBody));
    let came = make(&mut bench, spec);
    let want = 8_000.0 - 16.0 * 20.0 + 16.0 * 5.0;
    assert!(
        matches!(&came, Came::Built(held) if held.bodies == 1 && (held.volume - want).abs() < 1e-3),
        "the boss on the top: {came:?}, not one body of {want}"
    );
}

/// The legs of a chamfer of a rim: how far it reaches across the top and how far down the side.
#[derive(Clone, Copy)]
struct Legs {
    radial: f64,
    axial: f64,
}

/// The volume a chamfer of `legs` takes from the rim of a cylinder of radius 10: the triangle of its section carried
/// round, Pappus.
fn ring_taken(legs: Legs) -> f64 {
    2.0 * PI * (10.0 - legs.radial / 3.0) * (legs.radial * legs.axial / 2.0)
}

/// A cylinder of radius 10 and height 20 on the table, its node and its top rim.
fn rimmed(bench: &mut Bench) -> Rim {
    let node = made_node(
        bench,
        FeatureKind::Primitive(PrimitiveFeature {
            shape: PrimitiveShape::Cylinder { radius: Value::literal(10.0), height: Value::literal(20.0) },
            placement: Placement::IDENTITY,
            combine: Combine::NewBody,
        }),
    );
    let name = bench.edges_at(node, 20.0).into_iter().next().expect("the top rim");
    Rim { node, rim: TopoRef::one(bench.pick(node, name)) }
}

/// A cylinder and its top rim.
struct Rim {
    node: qymcad_doc::Id<qymcad_doc::Node>,
    rim: TopoRef,
}

/// The chamfer of `size` on the top rim of `rim`, measured from the face `from` of the pair.
fn chamfer(rim: &Rim, size: ChamferSize, from: FaceOfPair) -> FeatureKind {
    FeatureKind::Chamfer(ChamferFeature {
        source: Bench::body_ref(rim.node),
        edges: rim.rim.clone(),
        size,
        reference: ChamferReference {
            face: None,
            otherwise: from,
            order: qymcad_doc::LegOrder::Axes,
            turned: Vec::new(),
        },
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::ChamferCorner::Flat,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        edge_sizes: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        counted_from: Vec::new(),
    })
}

/// What a chamfer of the table takes off the cylinder, and what it may take at k = 3 and at k = 2: the two orders of
/// two distances, as which face of the pair is the first is the kernel's.
struct Cut {
    name: &'static str,
    size: ChamferSize,
    from: FaceOfPair,
    at_three: [f64; 2],
    at_two: [f64; 2],
}

/// What a chamfer of the table took, at k = 3 and k = 2.
struct Took {
    at_three: f64,
    at_two: f64,
}

#[test]
fn a_chamfer_takes_what_its_sizes_say_and_follows_a_parameter() {
    let cylinder = PI * 100.0 * 20.0;
    let both = |radial: f64, axial: f64| {
        [ring_taken(Legs { radial, axial }), ring_taken(Legs { radial: axial, axial: radial })]
    };
    let two = || ChamferSize::TwoDistances { first: written("k"), second: written("k / 2") };
    let rows = [
        Cut {
            name: "one distance of 1.5",
            size: ChamferSize::Symmetric { distance: Value::literal(1.5) },
            from: FaceOfPair::First,
            at_three: both(1.5, 1.5),
            at_two: both(1.5, 1.5),
        },
        Cut {
            name: "two distances",
            size: two(),
            from: FaceOfPair::First,
            at_three: both(3.0, 1.5),
            at_two: both(2.0, 1.0),
        },
        Cut {
            name: "two distances from the other face",
            size: two(),
            from: FaceOfPair::Second,
            at_three: both(3.0, 1.5),
            at_two: both(2.0, 1.0),
        },
        Cut {
            name: "a distance and an angle",
            size: ChamferSize::DistanceAngle { distance: Value::literal(2.5), angle: Value::literal(45.0) },
            from: FaceOfPair::First,
            at_three: both(2.5, 2.5),
            at_two: both(2.5, 2.5),
        },
    ];
    let near = |got: f64, wants: [f64; 2]| wants.iter().any(|want| (got - want).abs() < 0.01 * want);
    let mut faults = Vec::new();
    let mut took = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-chamfer-{}", row.name.replace(' ', "-")));
        bench.param("k", 3.0);
        let rim = rimmed(&mut bench);
        let came = make(&mut bench, chamfer(&rim, row.size, row.from));
        if !matches!(came, Came::Built(_)) {
            faults.push(format!("{}: {came:?}", row.name));
            continue;
        }
        let at_three = cylinder - part_exact_volume(&mut bench);
        bench.set_param("k", 2.0);
        let measured = Took { at_three, at_two: cylinder - part_exact_volume(&mut bench) };
        if !near(measured.at_three, row.at_three) || !near(measured.at_two, row.at_two) {
            faults.push(format!(
                "{}: took {} and, k = 2, {}; wanted one of {:?} and {:?}",
                row.name, measured.at_three, measured.at_two, row.at_three, row.at_two
            ));
        }
        took.push(measured);
    }
    // the two distances measured from the other face of the pair change places
    if let [_, first, second, _] = took.as_slice()
        && (first.at_three - second.at_three).abs() < 1e-3
    {
        faults.push(format!(
            "the two distances take {} from either face: the face measured from changed nothing",
            first.at_three
        ));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SHELL AND TWO ARRAYS EACH USE UP THE BODY BEFORE THEM, AND THE BLOCK MADE BIGGER REBUILDS THE CHAIN: a cube of
/// side `s` = 20 shelled 2 thick open at its top, three in a row 25 apart, and that row six times round the part's Z:
/// every node built, one body left at each step, the shell holding 8 000 less its hollow and the row three times it;
/// `s` set to 22 grows the row's body.
#[test]
fn a_shell_and_two_arrays_each_use_up_the_body_before_them_and_the_block_rebuilds_them() {
    let mut bench = Bench::new("ported-shell-arrays");
    bench.param("s", 20.0);
    let block = made_node(
        &mut bench,
        FeatureKind::Primitive(PrimitiveFeature {
            shape: PrimitiveShape::Box { width: written("s"), depth: written("s"), height: written("s") },
            placement: Placement::IDENTITY,
            combine: Combine::NewBody,
        }),
    );
    let shell = FeatureKind::Shell(ShellFeature {
        reach: qymcad_doc::EdgeReach::PickedOnly,
        source: Bench::body_ref(block),
        open: face_facing(&bench, UP),
        thickness: Value::literal(2.0),
        side: ShellSide::Inward,
    });
    let hollowed = make(&mut bench, shell);
    let walls = 8_000.0 - 16.0 * 16.0 * 18.0;
    assert!(
        matches!(&hollowed, Came::Built(held) if held.bodies == 1 && (held.volume - walls).abs() < WITHIN.share * walls),
        "the shell: {hollowed:?}, not one body of {walls}"
    );
    let shell_node = bench.derived().nodes().keys().copied().max().expect("the shell");
    let step = |x: f64| XyzValues { x: Value::literal(x), y: Value::literal(0.0), z: Value::literal(0.0) };
    let one = || qymcad_doc::ArrayRow { count: Value::literal(1.0), step: qymcad_doc::RowStep::Vector(step(0.0)) };
    let row = FeatureKind::LinearArray(LinearArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: Vec::new(),
        source: Bench::body_ref(shell_node),
        first: qymcad_doc::ArrayRow { count: Value::literal(3.0), step: qymcad_doc::RowStep::Vector(step(25.0)) },
        second: one(),
        third: one(),
    });
    let rowed = make(&mut bench, row);
    assert!(
        matches!(&rowed, Came::Built(held) if held.bodies == 1 && (held.volume - 3.0 * walls).abs() < WITHIN.share * walls),
        "the row: {rowed:?}, not one body of three shells"
    );
    let row_node = bench.derived().nodes().keys().copied().max().expect("the row");
    let ring = FeatureKind::CircularArray(CircularArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: Vec::new(),
        source: Bench::body_ref(row_node),
        count: Value::literal(6.0),
        angle: Value::literal(360.0),
        axis: ArrayAxis::Part(qymcad_doc::Axis3::Z),
    });
    let ringed = make(&mut bench, ring);
    assert!(matches!(&ringed, Came::Built(held) if held.bodies == 1), "the ring: {ringed:?}, not one body");
    let before = part_holds(&bench).volume;
    bench.set_param("s", 22.0);
    let after = part_holds(&bench);
    assert!(after.bodies == 1 && after.volume > before + 1.0, "s set to 22: {after:?}, against {before} before");
}

/// A cut of the table: how it reaches from its plane and what it takes of a square of 4 through the cube.
struct Reach {
    name: &'static str,
    extent: Extent,
    taken: f64,
}

/// A CUT OF A LENGTH GOES AS ITS EXTENT SAYS: a square of 4 on a plane 10 up through the middle of the cube cut
/// symmetric 6 (3 each way), 2 down and 5 up, through all along the plane's normal, against it, and both ways: it
/// takes 16 times 6, 7, 10, 10 and 20.
/// How far a cut of the square may stand off its exact volume: the micrometre an end on the sketch plane is set back
/// by, over the 16 mm^2 of the square, and a little.
const SET_BACK_SLACK: f64 = 16.0 * 1e-3 + 1e-3;

#[test]
fn a_cut_of_a_length_goes_as_its_extent_says() {
    let rows = [
        Reach { name: "symmetric 6", extent: Extent::Symmetric { value: Value::literal(6.0) }, taken: 16.0 * 6.0 },
        Reach {
            name: "5 one way and 2 the other",
            extent: Extent::TwoSides { first: Value::literal(5.0), second: Value::literal(2.0) },
            taken: 16.0 * 7.0,
        },
        Reach { name: "through all up", extent: Extent::ThroughAll { side: Sides::AlongNormal }, taken: 16.0 * 10.0 },
        Reach {
            name: "through all down",
            extent: Extent::ThroughAll { side: Sides::AgainstNormal },
            taken: 16.0 * 10.0,
        },
        Reach { name: "through all both ways", extent: Extent::ThroughAllBothSides, taken: 16.0 * 20.0 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-cut-reach-{}", row.name.replace(' ', "-")));
        let _cube = cube(&mut bench);
        let middle = sketch_at(&mut bench, 10.0);
        middle_square(&mut bench, middle);
        let spec = prism(contours_of(&bench, middle), row.extent, Combine::Cut(Target::PartBody));
        let came = make(&mut bench, spec);
        let want = 8_000.0 - row.taken;
        // an end of a cut on its sketch plane is set back by a micrometre (the kernel's QYM_SET_BACK): 0.016 mm^3 more
        // taken through the 16 mm^2 square, as the released kernel took
        if !matches!(&came, Came::Built(held) if (held.volume - want).abs() < SET_BACK_SLACK) {
            faults.push(format!("{}: {came:?}, not {want}", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
