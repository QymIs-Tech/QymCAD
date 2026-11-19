//! THE PICK WALKS THE PARTS IT POINTS AT, NOT EVERY PART: in an assembly of 64 blocks standing in a row, the ray under
//! the pointer onto the first block and the reach round an edge of it look at no more than three times what they look
//! at with the first block alone. Counted by the walk itself ([`qymcad_scene::Visited`]), not timed: a walk of every
//! part would look at 64 boxes at the least, and the clock says only what the machine is.

use qymcad_doc::ComponentRec;
use qymcad_math::{AxisLine, Length, Placement, Point3, Relative, Unit3, Vec3};
use qymcad_scene::{ConeReach, EdgeProbe, RayStart, SceneCache, SceneRay, Visited};

use crate::kit::{Bench, Kind, ViewAsk};

/// How many times more a walk among many parts may look at than among one.
const AT_MOST: u32 = 3;

/// The walks of the ray onto the first block and of the reach round its edge, in an assembly of `parts` blocks
/// 20 x 20 x 10 standing 30 mm apart along X, the first about the origin.
fn walks(parts: u32) -> Walks {
    let mut bench = Bench::new(&format!("pick-walk-{parts}"));
    let root = bench.root();
    for k in 0..parts {
        let placement = Placement::shift(Vec3 { x: 30.0 * f64::from(k), y: 0.0, z: 0.0 });
        let part: qymcad_doc::Id<ComponentRec> = bench.component(Kind::Part, root, placement);
        let _block = bench.block_in(part, Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        bench.in_root();
    }
    bench.settle();
    let scene = bench.scene(&ViewAsk::default(), &mut SceneCache::default());
    let down = |at: Point3| SceneRay {
        line: AxisLine { origin: at, direction: Unit3::Z.reversed() },
        start: RayStart::WholeLine,
    };
    let cast = scene.cast(down(Point3 { x: 0.0, y: 0.0, z: 100.0 }), &|_| true);
    let reach = ConeReach { at_origin: Length::mm(0.5), spread: Relative { share: 0.0 } };
    let edges = scene.edges_near(EdgeProbe { ray: down(Point3 { x: 10.0, y: 0.0, z: 100.0 }), reach });
    assert!(cast.hit.is_some(), "GUARD: the ray onto the first block of {parts} meets it");
    assert!(!edges.segments.is_empty(), "GUARD: the reach round the edge of the first block of {parts} finds it");
    Walks { cast: cast.visited, edges: edges.visited }
}

/// What the two walks looked at.
#[derive(Debug)]
struct Walks {
    cast: Visited,
    edges: Visited,
}

/// All a walk looked at.
fn looked(visited: Visited) -> u32 {
    visited.nodes.saturating_add(visited.tests)
}

#[test]
fn a_pick_among_many_parts_walks_only_the_parts_it_points_at() {
    let one = walks(1);
    let many = walks(64);
    let mut faults = Vec::new();
    if looked(many.cast) > AT_MOST * looked(one.cast) {
        faults.push(format!("the ray looked at {:?} among 64 blocks, {:?} on one", many.cast, one.cast));
    }
    if looked(many.edges) > AT_MOST * looked(one.edges) {
        faults.push(format!("the reach looked at {:?} among 64 blocks, {:?} on one", many.edges, one.edges));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
