//! A tangent mate lays its surfaces on each other on the side the parts stand on: a shaft standing in the hole of a
//! bushing stays inside it and touches its wall, a shaft beside a post touches it from outside, a shaft above a block
//! lies on its top, a shaft under a plate stays under the plane of the face picked, whichever surface was picked
//! first; and a shaft standing upside down in the hole, its axis running against the hole's, is not turned over.
//! Reported behaviour: a shaft inside a bushing was pushed outside it; a shaft under a plate was moved above it.

use qymcad_doc::{
    AnyId, BodyRef, ComponentRec, FeatureKind, HoleFeature, HolePlace, HoleShape, HoleShift, Id, NodePlace, Picked,
    TangentMate, TangentSurface, TopoRef, Value,
};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::{Angle, AxisLine, Placement, Plane, Point2, Rotation3, Vec3};
use qymcad_ops::{AssemblyOp, ContextPath, FeatureOp, MateSpec, NewComponent, NewFeature, NewMate, OpRequest};
use qymcad_rebuild::BodyKey;
use qymcad_session::{ContextChange, Navigated};

use crate::bench::{Bench, Circle};

/// What a part of a row is made of.
#[derive(Clone, Copy, Debug)]
enum Make {
    /// A block 40 x 40 x 10 with a hole of diameter 20 and depth 8 drilled into the middle of its top.
    Bushing,
    /// A round post of radius 10 and height 10.
    Post,
    /// A block 40 x 40 x 10.
    Block,
    /// A plate 40 x 40 x 1.
    Plate,
    /// A round shaft of radius 5 and length 30.
    Shaft,
}

/// Which surface the mate takes first.
#[derive(Clone, Copy, Debug)]
enum First {
    /// The grounded part's.
    Grounded,
    /// The shaft's.
    Shaft,
}

/// What the solve must come to.
#[derive(Clone, Copy, Debug)]
enum Expect {
    /// The axes parallel and this far apart, mm, the shaft not turned over.
    AxesApart(f64),
    /// The shaft's axis parallel to the face picked and this far along its normal, mm: below it when negative.
    AxisOver(f64),
}

/// A row: the grounded part, where the shaft stands to begin with, which surface comes first, and the outcome.
struct Row {
    grounded: Make,
    shaft_at: Placement,
    first: First,
    expect: Expect,
}

fn rows() -> Vec<Row> {
    let lying = Placement {
        rotation: Rotation3::about(Vec3 { x: 1.0, y: 0.0, z: 0.0 }.unit().expect("an axis"), Angle::degrees(90.0)),
        shift: Vec3 { x: 2.0, y: 3.0, z: 18.0 },
    };
    let under = Placement { shift: Vec3 { x: 2.0, y: 3.0, z: -8.0 }, ..lying };
    vec![
        Row {
            grounded: Make::Bushing,
            shaft_at: Placement::shift(Vec3 { x: 3.0, y: 0.0, z: -10.0 }),
            first: First::Grounded,
            expect: Expect::AxesApart(5.0),
        },
        Row {
            grounded: Make::Bushing,
            shaft_at: Placement::shift(Vec3 { x: 0.0, y: -2.0, z: -10.0 }),
            first: First::Shaft,
            expect: Expect::AxesApart(5.0),
        },
        Row {
            grounded: Make::Bushing,
            shaft_at: Placement {
                rotation: Rotation3::about(
                    Vec3 { x: 1.0, y: 0.0, z: 0.0 }.unit().expect("an axis"),
                    Angle::degrees(180.0),
                ),
                shift: Vec3 { x: 3.0, y: 0.0, z: 20.0 },
            },
            first: First::Grounded,
            expect: Expect::AxesApart(5.0),
        },
        Row {
            grounded: Make::Post,
            shaft_at: Placement::shift(Vec3 { x: 18.0, y: 0.0, z: 0.0 }),
            first: First::Grounded,
            expect: Expect::AxesApart(15.0),
        },
        Row { grounded: Make::Block, shaft_at: lying, first: First::Grounded, expect: Expect::AxisOver(5.0) },
        Row { grounded: Make::Block, shaft_at: lying, first: First::Shaft, expect: Expect::AxisOver(5.0) },
        Row { grounded: Make::Plate, shaft_at: under, first: First::Grounded, expect: Expect::AxisOver(-5.0) },
        Row { grounded: Make::Plate, shaft_at: under, first: First::Shaft, expect: Expect::AxisOver(-5.0) },
    ]
}

/// The part worked in made of `make`.
fn make(bench: &mut Bench, make: Make) {
    match make {
        Make::Bushing => {
            let block = bench.block(Vec3 { x: 40.0, y: 40.0, z: 10.0 });
            let part = bench.part();
            let key = BodyKey::own(block);
            let top = {
                let read = bench.session.read();
                let body = read.derived().body(key).expect("the block is built");
                let top = flat_face(body, |plane| plane.normal.get().z > 0.9).expect("the top of the block");
                Picked { name: top, seen: read.derived().seen_place(key, top) }
            };
            let hole = HoleFeature {
                source: BodyRef { node: key.node, slot: key.slot },
                place: HolePlace::Face {
                    face: TopoRef::one(top),
                    shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) },
                },
                diameter: Value::literal(20.0),
                depth: Value::literal(8.0),
                shape: HoleShape::Simple,
            };
            let feature = NewFeature { spec: FeatureKind::Hole(hole), part, place: NodePlace::AtBar };
            let _drilled = bench.run(&OpRequest::Feature(FeatureOp::Create(Box::new(feature))));
            bench.settle();
        }
        Make::Post | Make::Shaft => {
            let (radius, height) = match make {
                Make::Post => (10.0, 10.0),
                Make::Shaft | Make::Bushing | Make::Block | Make::Plate => (5.0, 30.0),
            };
            let sketch = bench.sketch();
            bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius });
            let _ = bench.extrude(sketch, height);
            bench.settle();
        }
        Make::Block => {
            let _ = bench.block(Vec3 { x: 40.0, y: 40.0, z: 10.0 });
        }
        Make::Plate => {
            let _ = bench.block(Vec3 { x: 40.0, y: 40.0, z: 1.0 });
        }
    }
}

/// The name of the flat face of `body` whose plane `wanted` takes, the highest of them.
pub(crate) fn flat_face(
    body: &qymcad_rebuild::BodyDerived,
    wanted: impl Fn(&Plane) -> bool,
) -> Option<qymcad_doc::NameId> {
    body.kinds
        .surfaces()
        .iter()
        .filter(|(_, kind)| **kind == SurfaceKind::Plane)
        .filter_map(|(name, _)| body.face_plane(*name).map(|plane| (*name, plane)))
        .filter(|(_, plane)| wanted(plane))
        .max_by(|a, b| a.1.origin.z.total_cmp(&b.1.origin.z))
        .map(|(name, _)| name)
}

/// The face of the part `owner` a person picks for the mate: the round face of a shaft, a post or a hole, the top of a
/// block; and where it stands in the part (its axis, or its plane).
struct Face {
    surface: TangentSurface,
    axis: Option<AxisLine>,
    plane: Option<Plane>,
}

fn face_of(bench: &Bench, owner: Id<ComponentRec>, make: Make) -> Face {
    let read = bench.session.read();
    let derived = read.derived();
    let (key, body) = derived
        .bodies()
        .iter()
        .find(|(_, b)| b.owner == owner && b.consumed_by.is_none())
        .expect("the part has a body shown");
    let name = match make {
        Make::Block | Make::Plate => flat_face(body, |plane| plane.normal.get().z > 0.9).expect("the top of the block"),
        Make::Bushing | Make::Post | Make::Shaft => body
            .kinds
            .surfaces()
            .iter()
            .find(|(_, kind)| **kind == SurfaceKind::Cylinder)
            .map(|(name, _)| *name)
            .expect("a round face"),
    };
    let surface = bench.face_anchor(*key, name);
    Face { surface: TangentSurface { owner, surface }, axis: body.kinds.axis(name), plane: body.face_plane(name) }
}

/// How far the solve came from what the row expects, or what is wrong; `None` when it holds.
fn missed(row: &Row, faces: &FacesOf, poses: &PosesOf) -> Option<String> {
    let FacesOf { grounded, shaft } = faces;
    let shaft_axis = shaft.axis?.moved(poses.shaft);
    let z = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    let (up, was_up) = (poses.shaft.rotation.apply(z), row.shaft_at.rotation.apply(z));
    match row.expect {
        Expect::AxesApart(apart) => {
            let axis = grounded.axis?.moved(poses.grounded);
            let dir = axis.direction.get();
            let gap = shaft_axis.origin - axis.origin;
            let across = (gap - dir * dir.dot(gap)).length();
            let parallel = dir.cross(shaft_axis.direction.get()).length();
            let fine = (across - apart).abs() < 1e-4 && parallel < 1e-6 && up.dot(was_up) > 1.0 - 1e-6;
            (!fine).then(|| {
                format!(
                    "axes {across:.4} apart (want {apart}), off parallel {parallel:.2e}, up {up:?} (was {was_up:?})"
                )
            })
        }
        Expect::AxisOver(above) => {
            let plane = grounded.plane?;
            let normal = poses.grounded.rotation.apply(plane.normal.get());
            let origin = poses.grounded.point(plane.origin);
            let height = normal.dot(shaft_axis.origin - origin);
            let square = normal.dot(shaft_axis.direction.get()).abs();
            let fine = (height - above).abs() < 1e-4 && square < 1e-6;
            (!fine).then(|| format!("axis {height:.4} above the top (want {above}), off flat {square:.2e}"))
        }
    }
}

/// Where the solve stood the two parts, in the world.
struct PosesOf {
    grounded: Placement,
    shaft: Placement,
}

/// The faces of the mate on the grounded part and on the shaft.
struct FacesOf {
    grounded: Face,
    shaft: Face,
}

#[test]
fn a_tangent_mate_lays_its_surfaces_on_the_side_the_parts_stand_on() {
    let mut failures = Vec::new();
    for (index, row) in rows().into_iter().enumerate() {
        let what = format!("{:?} {:?} first, row {index}", row.grounded, row.first);
        let mut bench = Bench::new(&format!("tangent-{index}"));
        let grounded = bench.part();
        make(&mut bench, row.grounded);
        let root = bench.session.read().doc().root();
        let new = NewComponent { parent: root, placement: row.shaft_at };
        let new_part = bench.run(&OpRequest::Assembly(AssemblyOp::NewPart(new)));
        let shaft = new_part
            .iter()
            .find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None })
            .expect("a component");
        assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::through(vec![shaft]))), Navigated::Moved);
        make(&mut bench, Make::Shaft);
        assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
        bench.ground(grounded);
        let held = face_of(&bench, grounded, row.grounded);
        let moved = face_of(&bench, shaft, Make::Shaft);
        let (first, second) = match row.first {
            First::Grounded => (held.surface.clone(), moved.surface.clone()),
            First::Shaft => (moved.surface.clone(), held.surface.clone()),
        };
        let mate = MateSpec::Tangent(TangentMate { first, second });
        let _mate = bench.run(&OpRequest::Assembly(AssemblyOp::AddMate(NewMate { kind: mate })));
        bench.settle();
        let read = bench.session.read();
        let solved = read.derived().assembly();
        let poses = PosesOf {
            grounded: solved.poses.get(&grounded).copied().unwrap_or(Placement::IDENTITY),
            shaft: solved.poses.get(&shaft).copied().unwrap_or(row.shaft_at),
        };
        match missed(&row, &FacesOf { grounded: held, shaft: moved }, &poses) {
            None => {}
            Some(why) => failures.push(format!("{what}: {why}; faults {:?}", solved.faults)),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
