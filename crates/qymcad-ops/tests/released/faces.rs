//! The tools that work a body by its faces hold the volume their geometry gives: a shell opened at one face or two
//! leaves walls of its thickness and a wall thicker than half the body is refused; a face pushed out or in moves by
//! its distance, a distance given by a parameter included; the four upright edges of a cube rounded by half its side
//! make it a cylinder, a radius under that takes the corner strips, and one past it is refused.

use std::f64::consts::PI;

use qymcad_doc::{
    Combine, FeatureKind, FilletFeature, Id, Node, PushFaceFeature, ShellFeature, ShellSide, TopoRef, Value,
};
use qymcad_math::Vec3;

use crate::bench::{Bench, Block, DOWN, UP};
use crate::kit::{Came, as_wanted, cube, face_facing, face_picked, make, part_holds, written};

/// A bench holding a cube 20 x 20 x 20 on the table, and its node.
struct Cube {
    bench: Bench,
    node: Id<Node>,
}

/// A bench of its own under `name`, holding the cube.
fn on_a_cube(name: &str) -> Cube {
    let mut bench = Bench::new(&name.replace([' ', ','], "-"));
    let node = cube(&mut bench);
    Cube { bench, node }
}

/// A shell of the table: the faces opened, its thickness, and the volume left (none when it is refused).
struct Hollowed {
    name: &'static str,
    open: fn(&Bench) -> TopoRef,
    thickness: f64,
    volume: Option<f64>,
}

/// A SHELL LEAVES WALLS OF ITS THICKNESS: the cube opened at its top with walls of 2 keeps 8000 - 16 x 16 x 18; opened
/// at top and bottom, 8000 - 16 x 16 x 20; walls of 10.5, more than half the cube, leave nothing and are refused.
#[test]
fn a_shell_leaves_walls_of_its_thickness_and_one_past_half_the_body_is_refused() {
    let top = |bench: &Bench| face_facing(bench, UP);
    let both = |bench: &Bench| TopoRef::picks(vec![face_picked(bench, UP), face_picked(bench, DOWN)]);
    let rows = [
        Hollowed { name: "open at the top, 2", open: top, thickness: 2.0, volume: Some(8000.0 - 16.0 * 16.0 * 18.0) },
        Hollowed {
            name: "open top and bottom, 2",
            open: both,
            thickness: 2.0,
            volume: Some(8000.0 - 16.0 * 16.0 * 20.0),
        },
        Hollowed { name: "walls thicker than half the cube", open: top, thickness: 10.5, volume: None },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let Cube { mut bench, node } = on_a_cube(&format!("ported-shell-{}", row.name));
        let spec = FeatureKind::Shell(ShellFeature {
            reach: qymcad_doc::EdgeReach::PickedOnly,
            source: Bench::body_ref(node),
            open: (row.open)(&bench),
            thickness: Value::literal(row.thickness),
            side: ShellSide::Inward,
        });
        let came = make(&mut bench, spec);
        if !as_wanted(&came, row.volume) {
            faults.push(format!("{}: {came:?}, wanted {:?}", row.name, row.volume));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A FACE PUSHED MOVES BY ITS DISTANCE: the top of the cube pushed by `d`, d = 5, adds its area x 5, 10 000 in all; d
/// set to -5 takes as much off, 6000.
#[test]
fn a_face_pushed_by_a_parameter_moves_by_it_either_way() {
    let Cube { mut bench, node } = on_a_cube("ported-push-face-d");
    bench.param("d", 5.0);
    let spec = FeatureKind::PushFace(PushFaceFeature {
        source: Bench::body_ref(node),
        face: face_facing(&bench, UP),
        distance: written("d"),
    });
    let came = make(&mut bench, spec);
    let out = as_wanted(&came, Some(10_000.0));
    assert!(out, "the top pushed out by d = 5: {came:?}, not 10 000");
    bench.set_param("d", -5.0);
    let held = Came::Built(part_holds(&bench));
    assert!(as_wanted(&held, Some(6000.0)), "the top pushed in by d = -5: {held:?}");
}

/// A rounding of the table: its radius and the volume left (none when it is refused).
struct Rounded {
    radius: f64,
    volume: Option<f64>,
}

/// THE UPRIGHT EDGES OF A CUBE ROUNDED: a cube 4 x 4 x 4 rounded by 2 on its four upright edges is a cylinder of
/// pi 2^2 4; by 1.8 each edge loses (1 - pi / 4) 1.8^2 over its 4; by 2.5 the roundings would meet past the faces
/// and are refused.
#[test]
fn the_upright_edges_of_a_cube_rounded_by_half_its_side_make_a_cylinder() {
    let corner = |r: f64| (1.0 - PI / 4.0) * r * r * 4.0;
    let rows = [
        Rounded { radius: 2.0, volume: Some(PI * 4.0 * 4.0) },
        Rounded { radius: 1.8, volume: Some(64.0 - 4.0 * corner(1.8)) },
        Rounded { radius: 2.5, volume: None },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-fillet-cube-{}", row.radius));
        let node = bench.box_primitive(Block {
            size: Vec3 { x: 4.0, y: 4.0, z: 4.0 },
            at: Vec3::ZERO,
            combine: Combine::NewBody,
        });
        let upright: Vec<_> = bench
            .body(node)
            .built
            .edges()
            .iter()
            .filter(|e| (e.start.x - e.end.x).abs() < 1e-9 && (e.start.y - e.end.y).abs() < 1e-9)
            .map(|e| bench.pick(node, e.name))
            .collect();
        assert_eq!(upright.len(), 4, "the upright edges of the cube");
        let spec = FeatureKind::Fillet(FilletFeature {
            legs: qymcad_doc::FilletLegs::Equal,
            counted_from: Vec::new(),
            edge_spans: Vec::new(),
            partial: qymcad_doc::FilletPartial::Whole,
            source: Bench::body_ref(node),
            edges: TopoRef::picks(upright),
            radius: Value::literal(row.radius),
            at_vertices: Vec::new(),
            edge_radii: Vec::new(),
            along: Vec::new(),
            transition: qymcad_doc::FilletTransition::Smooth,
            reach: qymcad_doc::EdgeReach::TangentChain,
            corner: qymcad_doc::FilletCorner::Ball,
            by: qymcad_doc::FilletBy::Radius,
            section: qymcad_doc::FilletSection::Circular,
            tangency: Value::literal(1.0),
            overflow: qymcad_doc::BlendOverflow::KeepEdge,
        });
        let came = make(&mut bench, spec);
        if !as_wanted(&came, row.volume) {
            faults.push(format!("radius {}: {came:?}, wanted {:?}", row.radius, row.volume));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
