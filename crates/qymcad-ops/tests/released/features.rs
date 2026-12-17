//! The part operations that work a body by numbers hold the volume their geometry gives: a hole takes the volume of
//! its tool where its shift puts it, two take two, and a recess no wider than its hole is refused; a mirror keeps or
//! drops its source; a linear and a circular array multiply the body, follow a count given by a parameter, take time
//! in step with the copies, and a count past the program's limit is refused; an operation that changes nothing is
//! built green; a face thickened is a plate glued to the body, by a parameter too, and a thickness of zero is refused;
//! a split loses nothing, gives the whole body back when switched off, and a plane off the body is refused; a cut
//! right through leaves two bodies of one part.

use std::f64::consts::PI;

use qymcad_doc::{
    ArrayAxis, ArrayRow, BasePlane, CircularArrayFeature, Combine, FeatureKind, FeaturePlane, HoleFeature, HolePlace,
    HoleShape, HoleShift, LinearArrayFeature, MirrorFeature, MirrorKeeps, Node, NodeState, PrimitiveFeature,
    PrimitiveShape, RowStep, SplitBodyFeature, ThickenFeature, ThickenJoin, Value, XyzValues,
};
use qymcad_kernel_port::PieceCount;
use qymcad_math::{Placement, Vec3};
use qymcad_ops::{NodeStateChange, OpRequest, TimelineOp};

use crate::bench::{Bench, Block, UP, Want};
use crate::kit::{Came, WITHIN, cube, face_facing, made_node, make, part_holds, written};

/// A round tool by its diameter and its depth.
#[derive(Clone, Copy)]
pub(crate) struct Round {
    pub(crate) diameter: f64,
    pub(crate) depth: f64,
}

/// The volume of a round tool.
pub(crate) fn bore(tool: Round) -> f64 {
    PI * tool.diameter * tool.diameter / 4.0 * tool.depth
}

/// Whether `came` is a build of the part holding `volume` within the share.
fn holds(came: &Came, volume: f64) -> bool {
    matches!(came, Came::Built(held) if (Want { mm3: volume, within: WITHIN }).met_by(held.volume))
}

/// A hole of the table into the top of the cube.
struct Bored {
    name: &'static str,
    diameter: f64,
    depth: f64,
    shape: HoleShape,
    removed: Option<f64>,
}

#[test]
fn a_hole_takes_the_volume_of_its_tool_and_a_recess_no_wider_than_it_is_refused() {
    let recess = |diameter: f64, depth: f64| HoleShape::Counterbore {
        diameter: Value::literal(diameter),
        depth: Value::literal(depth),
    };
    let rows = [
        Bored {
            name: "simple d8 x 10",
            diameter: 8.0,
            depth: 10.0,
            shape: HoleShape::Simple,
            removed: Some(bore(Round { diameter: 8.0, depth: 10.0 })),
        },
        Bored {
            name: "counterbore d8 x 15 under d12 x 4",
            diameter: 8.0,
            depth: 15.0,
            shape: recess(12.0, 4.0),
            removed: Some(
                bore(Round { diameter: 8.0, depth: 15.0 }) + bore(Round { diameter: 12.0, depth: 4.0 })
                    - bore(Round { diameter: 8.0, depth: 4.0 }),
            ),
        },
        Bored {
            name: "blind d8.5 x 8",
            diameter: 8.5,
            depth: 8.0,
            shape: HoleShape::Simple,
            removed: Some(bore(Round { diameter: 8.5, depth: 8.0 })),
        },
        Bored {
            name: "countersink d8 x 15 under a cone of 16 at the mouth, 4 deep",
            diameter: 8.0,
            depth: 15.0,
            shape: HoleShape::Countersink { diameter: Value::literal(16.0), depth: Value::literal(4.0) },
            // the cone runs from the mouth of 16 down to the hole of 8 in its 4: a frustum of radii 8 and 4 in place
            // of the first 4 of the hole
            removed: Some(
                bore(Round { diameter: 8.0, depth: 15.0 }) + PI * 4.0 / 3.0 * (64.0 + 32.0 + 16.0)
                    - bore(Round { diameter: 8.0, depth: 4.0 }),
            ),
        },
        Bored {
            name: "a recess as wide as the hole",
            diameter: 8.0,
            depth: 15.0,
            shape: recess(8.0, 4.0),
            removed: None,
        },
        Bored {
            name: "a recess narrower than the hole",
            diameter: 8.0,
            depth: 15.0,
            shape: recess(6.0, 4.0),
            removed: None,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-hole-{}", row.name.replace(' ', "-")));
        let block = cube(&mut bench);
        let face = face_facing(&bench, UP);
        let spec = FeatureKind::Hole(HoleFeature {
            source: Bench::body_ref(block),
            place: HolePlace::Face { face, shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) } },
            diameter: Value::literal(row.diameter),
            depth: Value::literal(row.depth),
            shape: row.shape,
        });
        let came = make(&mut bench, spec);
        let fine = match row.removed {
            Some(removed) => holds(&came, 8000.0 - removed),
            None => matches!(came, Came::Refused(_)),
        };
        if !fine {
            faults.push(format!("{}: {came:?}, wanted {:?} removed", row.name, row.removed));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A hole d6 x 10 in the top of the cube, shifted `u` along the first axis of the face: the axis of its wall.
fn hole_axis(u: f64) -> Option<qymcad_math::AxisLine> {
    let mut bench = Bench::new(&format!("ported-hole-shifted-{u}"));
    let block = cube(&mut bench);
    let spec = FeatureKind::Hole(HoleFeature {
        source: Bench::body_ref(block),
        place: HolePlace::Face {
            face: face_facing(&bench, UP),
            shift: HoleShift { u: Value::literal(u), v: Value::literal(0.0) },
        },
        diameter: Value::literal(6.0),
        depth: Value::literal(10.0),
        shape: HoleShape::Simple,
    });
    let _came = make(&mut bench, spec);
    let body = bench.part_body(bench.part())?;
    let axes: Vec<qymcad_math::AxisLine> = body.kinds.axes().values().copied().collect();
    (axes.len() == 1).then(|| axes[0])
}

/// A HOLE STANDS WHERE ITS SHIFT PUTS IT: the wall of a hole shifted 5 along the first axis of the top of the cube
/// stands 5 from the wall of one in the middle of it.
#[test]
fn a_hole_shifted_stands_off_the_middle_by_its_shift() {
    let middle = hole_axis(0.0);
    let shifted = hole_axis(5.0);
    let apart = middle.zip(shifted).map(|(m, s)| m.distance(s.origin));
    assert!(
        apart.is_some_and(|d| (d - 5.0).abs() < 1e-6),
        "the walls stand {apart:?} apart, not 5: {middle:?} {shifted:?}"
    );
}

/// TWO HOLES ON ONE FACE TAKE TWO TOOLS: a hole d6 x 10 in the top of the cube, then a second one in the top of what
/// the first left, shifted the other way, leave 8000 less two tools.
#[test]
fn two_holes_on_one_face_take_two_tools() {
    let one = bore(Round { diameter: 6.0, depth: 10.0 });
    let mut bench = Bench::new("ported-hole-two");
    let mut source = cube(&mut bench);
    let mut came = None;
    for u in [5.0, -5.0] {
        let spec = FeatureKind::Hole(HoleFeature {
            source: Bench::body_ref(source),
            place: HolePlace::Face {
                face: face_facing(&bench, UP),
                shift: HoleShift { u: Value::literal(u), v: Value::literal(0.0) },
            },
            diameter: Value::literal(6.0),
            depth: Value::literal(10.0),
            shape: HoleShape::Simple,
        });
        source = made_node(&mut bench, spec);
        bench.settle();
        came = Some(Came::Built(part_holds(&bench)));
    }
    let came = came.expect("two holes");
    assert!(holds(&came, 8000.0 - 2.0 * one), "two holes: {came:?}, not {}", 8000.0 - 2.0 * one);
}

/// A cylinder of radius `radius` and height `height` standing at `at`.
fn cylinder(bench: &mut Bench, radius: f64, at: Vec3) -> qymcad_doc::Id<Node> {
    made_node(
        bench,
        FeatureKind::Primitive(PrimitiveFeature {
            shape: PrimitiveShape::Cylinder { radius: Value::literal(radius), height: Value::literal(2.0 * radius) },
            placement: Placement::shift(at),
            combine: Combine::NewBody,
        }),
    )
}

/// A mirror of the table: what it keeps and the volume of the part after it.
struct Kept {
    keeps: MirrorKeeps,
    volume: f64,
}

#[test]
fn a_mirror_keeps_its_source_or_only_the_image_as_asked() {
    let one = bore(Round { diameter: 20.0, depth: 20.0 });
    let mut faults = Vec::new();
    for Kept { keeps, volume } in
        [Kept { keeps: MirrorKeeps::Both, volume: 2.0 * one }, Kept { keeps: MirrorKeeps::Image, volume: one }]
    {
        let mut bench = Bench::new(&format!("ported-mirror-{keeps:?}"));
        let source = cylinder(&mut bench, 10.0, Vec3 { x: 30.0, y: 0.0, z: 0.0 });
        let came = make(
            &mut bench,
            FeatureKind::Mirror(MirrorFeature {
                source: Bench::body_ref(source),
                features: Vec::new(),
                plane: FeaturePlane::World(BasePlane::Yz),
                keeps,
            }),
        );
        if !holds(&came, volume) {
            faults.push(format!("{keeps:?}: {came:?}, not {volume}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// An operation that changes nothing of the body, and what it is.
struct Idle {
    name: &'static str,
    spec: fn(qymcad_doc::BodyRef) -> FeatureKind,
}

/// AN OPERATION THAT CHANGES NOTHING IS STILL BUILT: a cylinder about the origin mirrored onto itself across the YZ
/// plane, and a ring of two copies of it over 360 about its own axis, which lays the copy on the source, build green
/// and hold the one cylinder, its volume and its three faces.
#[test]
fn an_operation_that_changes_nothing_builds_and_keeps_the_volume() {
    let one = bore(Round { diameter: 20.0, depth: 20.0 });
    let rows = [
        Idle {
            name: "a mirror onto itself",
            spec: |source| {
                FeatureKind::Mirror(MirrorFeature {
                    source,
                    features: Vec::new(),
                    plane: FeaturePlane::World(BasePlane::Yz),
                    keeps: MirrorKeeps::Both,
                })
            },
        },
        Idle {
            name: "two copies in one place",
            spec: |source| {
                FeatureKind::CircularArray(CircularArrayFeature {
                    keeps: qymcad_doc::ArrayKeeps::United,
                    features: Vec::new(),
                    source,
                    count: Value::literal(2.0),
                    angle: Value::literal(360.0),
                    axis: ArrayAxis::Part(qymcad_doc::Axis3::Z),
                })
            },
        },
    ];
    let mut faults = Vec::new();
    for idle in rows {
        let mut bench = Bench::new(&format!("ported-idle-{}", idle.name.replace(' ', "-")));
        let source = cylinder(&mut bench, 10.0, Vec3::ZERO);
        let came = make(&mut bench, (idle.spec)(Bench::body_ref(source)));
        // the cylinder's three faces: a side, a top and a bottom, none split by the copy laid over it
        if !holds(&came, one) || !matches!(&came, Came::Built(held) if held.faces == 3) {
            faults.push(format!("{}: {came:?}, not one cylinder of {one} and 3 faces", idle.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A row of an array: how many and the step between them.
fn row(count: f64, step: Vec3) -> ArrayRow {
    ArrayRow {
        count: Value::literal(count),
        step: RowStep::Vector(XyzValues {
            x: Value::literal(step.x),
            y: Value::literal(step.y),
            z: Value::literal(step.z),
        }),
    }
}

#[test]
fn a_linear_and_a_circular_array_multiply_the_body_and_a_count_past_the_limit_is_refused() {
    let one = bore(Round { diameter: 10.0, depth: 10.0 });
    let mut bench = Bench::new("ported-array-linear");
    let source = cylinder(&mut bench, 5.0, Vec3::ZERO);
    let grid = |first: f64, second: f64| {
        FeatureKind::LinearArray(LinearArrayFeature {
            keeps: qymcad_doc::ArrayKeeps::United,
            features: Vec::new(),
            source: Bench::body_ref(source),
            first: row(first, Vec3 { x: 20.0, y: 0.0, z: 0.0 }),
            second: row(second, Vec3 { x: 0.0, y: 25.0, z: 0.0 }),
            third: row(1.0, Vec3::ZERO),
        })
    };
    let past = make(&mut bench, grid(100_000.0, 100_000.0));
    assert!(matches!(past, Came::Refused(_)), "a grid of 1e10 copies: {past:?}");
    let came = make(&mut bench, grid(3.0, 2.0));
    assert!(holds(&came, 6.0 * one), "a grid of 3 x 2: {came:?}, not {}", 6.0 * one);

    let mut bench = Bench::new("ported-array-circular");
    let source = cylinder(&mut bench, 5.0, Vec3 { x: 30.0, y: 0.0, z: 0.0 });
    let ring = |count: f64| {
        FeatureKind::CircularArray(CircularArrayFeature {
            keeps: qymcad_doc::ArrayKeeps::United,
            features: Vec::new(),
            source: Bench::body_ref(source),
            count: Value::literal(count),
            angle: Value::literal(360.0),
            axis: ArrayAxis::Part(qymcad_doc::Axis3::Z),
        })
    };
    let past = make(&mut bench, ring(4e9));
    assert!(matches!(past, Came::Refused(_)), "a ring of 4e9 copies: {past:?}");
    let came = make(&mut bench, ring(4.0));
    assert!(holds(&came, 4.0 * one), "a ring of 4 over 360 deg: {came:?}, not {}", 4.0 * one);
}

/// A RING OF COPIES FOLLOWS ITS PARAMETER: a circular array of a cylinder whose count is `n`, n = 4, holds four
/// cylinders; n set to 6 rebuilds it to six.
#[test]
fn a_circular_array_of_a_count_given_by_a_parameter_follows_it() {
    let one = bore(Round { diameter: 10.0, depth: 10.0 });
    let mut bench = Bench::new("ported-array-count-n");
    bench.param("n", 4.0);
    let source = cylinder(&mut bench, 5.0, Vec3 { x: 30.0, y: 0.0, z: 0.0 });
    let spec = FeatureKind::CircularArray(CircularArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: Vec::new(),
        source: Bench::body_ref(source),
        count: written("n"),
        angle: Value::literal(360.0),
        axis: ArrayAxis::Part(qymcad_doc::Axis3::Z),
    });
    let came = make(&mut bench, spec);
    assert!(holds(&came, 4.0 * one), "a ring of n = 4: {came:?}, not {}", 4.0 * one);
    bench.set_param("n", 6.0);
    let six = Came::Built(part_holds(&bench));
    assert!(holds(&six, 6.0 * one), "a ring of n = 6: {six:?}, not {}", 6.0 * one);
}

/// A size the box of a body must have along X and along Y.
#[derive(Clone, Copy)]
struct Across {
    x: f64,
    y: f64,
}

/// Whether the body of `node` spans `across`.
fn spans(bench: &Bench, node: qymcad_doc::Id<Node>, across: Across) -> bool {
    let size = bench.size_of(node);
    let near = crate::kit::ROUND_ON_MESH;
    (size.x - across.x).abs() < near && (size.y - across.y).abs() < near
}

/// THE COPIES OF AN ARRAY STAND WHERE ITS FORMULAS PUT THEM: a row of three cylinders R5 whose step along X is `s`,
/// s = 20, spans 50 along X, and s = 30 lays them out to 70; two copies of a cylinder R5 at 30 off the axis turned
/// through an angle `a` - a partial turn puts the last copy at its end - span 40 by 40 at a = 90 and 70 by 10 at
/// a = 180.
#[test]
fn the_copies_of_an_array_stand_where_its_formulas_put_them() {
    let mut faults = Vec::new();
    let mut bench = Bench::new("ported-array-step-s");
    bench.param("s", 20.0);
    let source = cylinder(&mut bench, 5.0, Vec3::ZERO);
    let first = ArrayRow {
        count: Value::literal(3.0),
        step: RowStep::Vector(XyzValues { x: written("s"), y: Value::literal(0.0), z: Value::literal(0.0) }),
    };
    let spec = FeatureKind::LinearArray(LinearArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: Vec::new(),
        source: Bench::body_ref(source),
        first,
        second: row(1.0, Vec3::ZERO),
        third: row(1.0, Vec3::ZERO),
    });
    let array = made_node(&mut bench, spec);
    bench.settle();
    if !spans(&bench, array, Across { x: 50.0, y: 10.0 }) {
        faults.push(format!("a row of s = 20 spans {:?}, not 50 by 10", bench.size_of(array)));
    }
    bench.set_param("s", 30.0);
    if !spans(&bench, array, Across { x: 70.0, y: 10.0 }) {
        faults.push(format!("a row of s = 30 spans {:?}, not 70 by 10", bench.size_of(array)));
    }
    let mut bench = Bench::new("ported-array-angle-a");
    bench.param("a", 90.0);
    let source = cylinder(&mut bench, 5.0, Vec3 { x: 30.0, y: 0.0, z: 0.0 });
    let spec = FeatureKind::CircularArray(CircularArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: Vec::new(),
        source: Bench::body_ref(source),
        count: Value::literal(2.0),
        angle: written("a"),
        axis: ArrayAxis::Part(qymcad_doc::Axis3::Z),
    });
    let ring = made_node(&mut bench, spec);
    bench.settle();
    if !spans(&bench, ring, Across { x: 40.0, y: 40.0 }) {
        faults.push(format!("two copies over a = 90 span {:?}, not 40 by 40", bench.size_of(ring)));
    }
    bench.set_param("a", 180.0);
    if !spans(&bench, ring, Across { x: 70.0, y: 10.0 }) {
        faults.push(format!("two copies over a = 180 span {:?}, not 70 by 10", bench.size_of(ring)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A grid of copies: how many along X and along Y.
#[derive(Clone, Copy)]
struct Grid {
    along_x: f64,
    along_y: f64,
}

/// The seconds `grid` of cylinders of radius 1, 5 apart, takes to build; it must build whole.
fn grid_time(grid: Grid) -> f64 {
    let mut bench = Bench::new(&format!("ported-array-time-{}x{}", grid.along_x, grid.along_y));
    let source = cylinder(&mut bench, 1.0, Vec3::ZERO);
    let spec = FeatureKind::LinearArray(LinearArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: Vec::new(),
        source: Bench::body_ref(source),
        first: row(grid.along_x, Vec3 { x: 5.0, y: 0.0, z: 0.0 }),
        second: row(grid.along_y, Vec3 { x: 0.0, y: 5.0, z: 0.0 }),
        third: row(1.0, Vec3::ZERO),
    });
    let started = std::time::Instant::now();
    let came = make(&mut bench, spec);
    let took = started.elapsed().as_secs_f64();
    let copies = grid.along_x * grid.along_y;
    let one = bore(Round { diameter: 2.0, depth: 2.0 });
    assert!(holds(&came, copies * one), "a grid of {copies}: {came:?}, not {}", copies * one);
    took
}

/// THE UNION OF COPIES IS LINEAR IN THEIR NUMBER: a grid of 2000 apart takes at most six times the time of one of
/// 500 - four times is linear, the rest is slack for a loaded machine; a union that grows with the square of the
/// copies takes sixteen. A grid of 20 is built first, so the first start of the kernel is in none of the two.
#[test]
fn a_linear_array_takes_time_in_step_with_its_copies() {
    let _warm = grid_time(Grid { along_x: 5.0, along_y: 4.0 });
    let five_hundred = grid_time(Grid { along_x: 25.0, along_y: 20.0 });
    let two_thousand = grid_time(Grid { along_x: 50.0, along_y: 40.0 });
    assert!(
        two_thousand <= 6.0 * five_hundred,
        "2000 copies took {two_thousand:.2} s, 500 took {five_hundred:.2} s: {:.1} times",
        two_thousand / five_hundred
    );
}

#[test]
fn a_face_thickened_is_a_plate_glued_to_its_body_and_a_thickness_of_zero_is_refused() {
    let mut faults = Vec::new();
    let plates = [
        Plate { thickness: 3.0, volume: Some(9200.0) },
        Plate { thickness: 5.0, volume: Some(10_000.0) },
        Plate { thickness: 0.0, volume: None },
    ];
    for Plate { thickness, volume } in plates {
        let mut bench = Bench::new(&format!("ported-thicken-{thickness}"));
        let block = cube(&mut bench);
        let face = face_facing(&bench, UP);
        let spec = FeatureKind::Thicken(ThickenFeature {
            source: Bench::body_ref(block),
            face,
            thickness: Value::literal(thickness),
            join: ThickenJoin::Into(Bench::body_ref(block)),
        });
        let came = make(&mut bench, spec);
        let fine = match volume {
            Some(volume) => holds(&came, volume) && matches!(&came, Came::Built(held) if held.bodies == 1),
            None => matches!(came, Came::Refused(_)),
        };
        if !fine {
            faults.push(format!("thickness {thickness}: {came:?}, wanted {volume:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A plate of the table: its thickness and the part after it, none when refused.
struct Plate {
    thickness: f64,
    volume: Option<f64>,
}

/// A split of the table: the plane's height over the table, and the pieces, none when refused.
struct Cut {
    offset: f64,
    pieces: Option<Pieces>,
}

/// The volumes of the two pieces of a split: below the plane and above it.
#[derive(Clone, Copy, Debug)]
struct Pieces {
    below: f64,
    above: f64,
}

/// A PLATE FOLLOWS ITS PARAMETER OF THICKNESS: the top of the cube thickened by `t`, t = 3, is a plate of 1200 glued
/// on, 9200 in all; t set to 5 rebuilds it to 10 000.
#[test]
fn a_face_thickened_by_a_parameter_follows_it() {
    let mut bench = Bench::new("ported-thicken-t");
    bench.param("t", 3.0);
    let block = cube(&mut bench);
    let face = face_facing(&bench, UP);
    let spec = FeatureKind::Thicken(ThickenFeature {
        source: Bench::body_ref(block),
        face,
        thickness: written("t"),
        join: ThickenJoin::Into(Bench::body_ref(block)),
    });
    let came = make(&mut bench, spec);
    assert!(holds(&came, 9200.0), "a plate of t = 3: {came:?}, not 9200");
    bench.set_param("t", 5.0);
    let five = Came::Built(part_holds(&bench));
    assert!(holds(&five, 10_000.0), "a plate of t = 5: {five:?}, not 10 000");
}

/// The volumes of the live solid bodies of the bench's part, lowest body first.
fn pieces(bench: &Bench) -> Vec<f64> {
    let read = bench.session.read();
    let mut found: Vec<Piece> = read
        .derived()
        .bodies()
        .values()
        .filter(|b| b.owner == bench.part() && b.consumed_by.is_none())
        .map(|b| Piece {
            middle: b.built.mesh().bounds().centre().expect("a body takes room").z,
            volume: b.built.mesh().volume(),
        })
        .collect();
    found.sort_by(|a, b| a.middle.total_cmp(&b.middle));
    found.into_iter().map(|p| p.volume).collect()
}

/// A body of the part: the height of the middle of its box and its volume.
struct Piece {
    middle: f64,
    volume: f64,
}

#[test]
fn a_split_leaves_pieces_of_the_whole_and_a_plane_off_the_body_is_refused() {
    let rows = [
        Cut { offset: 10.0, pieces: Some(Pieces { below: 4000.0, above: 4000.0 }) },
        Cut { offset: 5.0, pieces: Some(Pieces { below: 2000.0, above: 6000.0 }) },
        Cut { offset: 15.0, pieces: Some(Pieces { below: 6000.0, above: 2000.0 }) },
        Cut { offset: 30.0, pieces: None },
    ];
    let mut faults = Vec::new();
    for cut in rows {
        let mut bench = Bench::new(&format!("ported-split-{}", cut.offset));
        let block = cube(&mut bench);
        let spec = FeatureKind::SplitBody(SplitBodyFeature {
            source: Bench::body_ref(block),
            plane: FeaturePlane::World(BasePlane::Xy),
            offset: Value::literal(cut.offset),
            pieces: PieceCount::of(2),
        });
        let came = make(&mut bench, spec);
        let fine = match cut.pieces {
            Some(want) => {
                let got = pieces(&bench);
                got.len() == 2 && (got[0] - want.below).abs() < 1.0 && (got[1] - want.above).abs() < 1.0
            }
            None => matches!(came, Came::Refused(_)),
        };
        if !fine {
            faults.push(format!("a plane at {}: {came:?}, wanted {:?}", cut.offset, cut.pieces));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SPLIT SWITCHED OFF GIVES THE WHOLE BODY BACK: the cube split at 10 is two pieces of 4000; the split switched off
/// leaves one body of 8000, and switched on the two pieces again.
#[test]
fn a_split_switched_off_gives_the_whole_body_back() {
    let mut bench = Bench::new("ported-split-suppressed");
    let block = cube(&mut bench);
    let split = made_node(
        &mut bench,
        FeatureKind::SplitBody(SplitBodyFeature {
            source: Bench::body_ref(block),
            plane: FeaturePlane::World(BasePlane::Xy),
            offset: Value::literal(10.0),
            pieces: PieceCount::of(2),
        }),
    );
    bench.settle();
    let switch = |state| OpRequest::Timeline(TimelineOp::SetState(NodeStateChange { node: split, state }));
    let mut faults = Vec::new();
    let halves = |got: &[f64]| got.len() == 2 && got.iter().all(|v| (v - 4000.0).abs() < 1.0);
    if !halves(&pieces(&bench)) {
        faults.push(format!("split: {:?}, not two of 4000", pieces(&bench)));
    }
    let _off = bench.run(&switch(NodeState::Suppressed));
    bench.settle();
    let whole = pieces(&bench);
    if whole.len() != 1 || (whole[0] - 8000.0).abs() >= 1.0 {
        faults.push(format!("switched off: {whole:?}, not one of 8000"));
    }
    let _on = bench.run(&switch(NodeState::Active));
    bench.settle();
    if !halves(&pieces(&bench)) {
        faults.push(format!("switched on: {:?}, not two of 4000", pieces(&bench)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CUT RIGHT THROUGH LEAVES TWO BODIES OF ONE PART: a slab 2 thick and wider and higher than the cube cut through
/// its middle leaves two pieces of 9 x 20 x 20 = 3600, both of the cube's part.
#[test]
fn a_cut_right_through_leaves_two_bodies_of_one_part() {
    let mut bench = Bench::new("ported-cut-through");
    let _block = cube(&mut bench);
    let _slab = bench.box_primitive(Block {
        size: Vec3 { x: 2.0, y: 40.0, z: 40.0 },
        at: Vec3 { x: 0.0, y: 0.0, z: -10.0 },
        combine: Combine::Cut(qymcad_doc::Target::PartBody),
    });
    bench.settle();
    let got = pieces(&bench);
    assert!(
        got.len() == 2 && got.iter().all(|v| (v - 3600.0).abs() < 1.0),
        "the pieces of the part: {got:?}, not two of 3600"
    );
}

/// Where the copies of a ring turn about, and the box they span: along X, Y and Z.
struct RingAbout {
    name: &'static str,
    axis: ArrayAxis,
    spans: Vec3,
}

/// A RING TURNS ABOUT THE AXIS IT NAMES: two copies of a cylinder R5, 10 high, standing at x = 30, turned through
/// 180 deg about the X axis of the part span 10 x 10 x 20, about its Y axis 70 x 10 x 20, about its Z axis 70 x 10 x 10,
/// and about a construction line of a sketch on XY drawn along Y as about the part's Y axis.
/// Reported behaviour: the circular pattern of a part turned only about Z or an axis picked; X, Y and a line of a
/// sketch could not be chosen.
#[test]
fn a_ring_turns_about_the_axis_of_the_part_or_the_line_of_a_sketch_it_names() {
    let mut faults = Vec::new();
    for about in ["x", "y", "z", "line"] {
        let mut bench = Bench::new(&format!("ring-about-{about}"));
        let source = cylinder(&mut bench, 5.0, Vec3 { x: 30.0, y: 0.0, z: 0.0 });
        let ring = match about {
            "x" => RingAbout {
                name: "X",
                axis: ArrayAxis::Part(qymcad_doc::Axis3::X),
                spans: Vec3 { x: 10.0, y: 10.0, z: 20.0 },
            },
            "y" => RingAbout {
                name: "Y",
                axis: ArrayAxis::Part(qymcad_doc::Axis3::Y),
                spans: Vec3 { x: 70.0, y: 10.0, z: 20.0 },
            },
            "z" => RingAbout {
                name: "Z",
                axis: ArrayAxis::Part(qymcad_doc::Axis3::Z),
                spans: Vec3 { x: 70.0, y: 10.0, z: 10.0 },
            },
            _ => {
                let sketch = bench.sketch();
                let along_y = qymcad_ops::Shape::Line(qymcad_ops::LineBy {
                    from: qymcad_ops::Spot::At(qymcad_math::Point2 { x: 0.0, y: 0.0 }),
                    to: qymcad_ops::Spot::At(qymcad_math::Point2 { x: 0.0, y: 10.0 }),
                });
                let drawn = bench.draw_as(sketch, along_y, qymcad_doc::EntityUse::Construction);
                let Some(line) = crate::bench::curves(&drawn).first().copied() else {
                    faults.push("GUARD the line is drawn".to_owned());
                    continue;
                };
                RingAbout {
                    name: "a line along Y",
                    axis: ArrayAxis::Line(line),
                    spans: Vec3 { x: 70.0, y: 10.0, z: 20.0 },
                }
            }
        };
        let spec = FeatureKind::CircularArray(CircularArrayFeature {
            keeps: qymcad_doc::ArrayKeeps::United,
            features: Vec::new(),
            source: Bench::body_ref(source),
            count: Value::literal(2.0),
            angle: Value::literal(180.0),
            axis: ring.axis,
        });
        let made = made_node(&mut bench, spec);
        bench.settle();
        let size = bench.size_of(made);
        let near = crate::kit::ROUND_ON_MESH;
        let off = (size.x - ring.spans.x).abs().max((size.y - ring.spans.y).abs()).max((size.z - ring.spans.z).abs());
        if off > near {
            faults.push(format!("about {}: spans {size:?}, not {:?}", ring.name, ring.spans));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
