//! THE BAR HOLDS THROUGH COPIES AND THREADS: patterns in a row, on a grid, round an axis and of a pattern, mirrors of a
//! part, of a revolve and of a pattern, splits of copies and copies of a split piece, blends on a copy, threads on a
//! shaft, a tube, a split piece and a copy, holes from sketch points on a block, a revolve and a loft. Every part is
//! held to the bar of the naming on every landing, built again with no edit names alike, and built with its first body
//! 1.5 longer every later step picks what it picked, under the same name.

use qymcad_kernel_port::{Joining, NameId};
use qymcad_math::{Point2, Point3, Span2, Unit3, Vec3};

use super::kit::{
    Broke, Chain, Edit, Named, Round, Section, bar_at, bar_of, boolean, chamfer, fillet, hold, holes, loft_of_circles,
    mirror, pattern, plane, row, site, split, take, thread, turns,
};
use crate::contract::fixture::level;

/// The chains of the patterns: one row per released check.
const PATTERNS: [Chain; 12] = [
    Chain { name: "a split after a pattern", build: split_after_a_pattern },
    Chain { name: "a mirrored part", build: mirrored_part },
    Chain { name: "a grid pattern", build: grid_pattern },
    Chain { name: "a mirrored revolve", build: mirrored_revolve },
    Chain { name: "a body cut through a pattern", build: cut_through_a_pattern },
    Chain { name: "a pattern of a pattern", build: pattern_of_a_pattern },
    Chain { name: "a fillet after a pattern", build: fillet_after_a_pattern },
    Chain { name: "a chamfer after a pattern", build: chamfer_after_a_pattern },
    Chain { name: "a split of a mirror", build: split_of_a_mirror },
    Chain { name: "an array of an array", build: array_of_an_array },
    Chain { name: "a mirror of an array", build: mirror_of_an_array },
    Chain { name: "an array of a split piece", build: array_of_a_split_piece },
];

/// The chains of the threads and holes: one row per released check.
const THREADS: [Chain; 10] = [
    Chain { name: "a threaded shaft", build: threaded_shaft },
    Chain { name: "holes from sketch points", build: holes_from_points },
    Chain { name: "a thread on a tube", build: thread_on_a_tube },
    Chain { name: "holes on a revolve", build: holes_on_a_revolve },
    Chain { name: "a thread after a split", build: thread_after_a_split },
    Chain { name: "an array after a thread", build: array_after_a_thread },
    Chain { name: "a thread on an array copy", build: thread_on_a_copy },
    Chain { name: "a split across a thread", build: split_across_a_thread },
    Chain { name: "a mirrored thread", build: mirrored_thread },
    Chain { name: "holes through a loft", build: holes_through_a_loft },
];

/// The chain of a split after a pattern.
fn split_after_a_pattern(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 24.0, y: 16.0, z: 10.0 }, e)?;
    let copies = n.on(body, pattern(turns(3, 240.0)))?;
    n.on(copies, split(level(5.0), 2))?;
    Ok(())
}

/// The chain of a mirrored part.
fn mirrored_part(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 18.0, y: 12.0, z: 8.0 }, e)?;
    n.on(body, mirror(plane(Point3::ORIGIN, Unit3::X)))?;
    Ok(())
}

/// The chain of a grid pattern.
fn grid_pattern(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 8.0, y: 6.0, z: 5.0 }, e)?;
    let lines = n.on(body, pattern(row(3, Vec3 { x: 12.0, y: 0.0, z: 0.0 })))?;
    n.on(lines, pattern(row(2, Vec3 { x: 0.0, y: 10.0, z: 0.0 })))?;
    Ok(())
}

/// The chain of a mirrored revolve.
fn mirrored_revolve(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let half = n.ring(Span2 { min: Point2 { x: 10.0, y: 2.0 }, max: Point2 { x: 18.0, y: 12.0 } }, 180.0, e)?;
    n.on(half, mirror(level(0.0)))?;
    Ok(())
}

/// The chain of a body cut through a pattern.
fn cut_through_a_pattern(n: &mut Named, e: Edit) -> Result<(), Broke> {
    // four blocks stacked 4 apart and a rod of R3 through every one of them
    let body = n.stock(Vec3 { x: 12.0, y: 10.0, z: 8.0 }, e)?;
    let stack = n.on(body, pattern(row(4, Vec3 { x: 0.0, y: 0.0, z: 12.0 })))?;
    let rod = n.make(bar_at(Round { radius: 3.0, length: 60.0 }, Point3 { x: 6.0, y: 5.0, z: -5.0 }))?;
    n.on(stack, boolean(rod, Joining::Cut))?;
    Ok(())
}

/// The chain of a pattern of a pattern.
fn pattern_of_a_pattern(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 8.0, y: 6.0, z: 5.0 }, e)?;
    let first = n.on(body, pattern(row(3, Vec3 { x: 12.0, y: 0.0, z: 0.0 })))?;
    n.on(first, pattern(turns(2, 360.0)))?;
    Ok(())
}

/// A body and an edge of it a later step picks.
struct OnCopy {
    /// The body.
    body: u64,
    /// The edge.
    edge: NameId,
}

/// Three copies of a block of 14 x 10 x 8, 20 apart along X, and the upright edge at the far corner of the second.
fn second_copy_edge(n: &mut Named, e: Edit) -> Result<OnCopy, Broke> {
    let body = n.stock(Vec3 { x: 14.0, y: 10.0, z: 8.0 }, e)?;
    let copies = n.on(body, pattern(row(3, Vec3 { x: 20.0 + e.grow, y: 0.0, z: 0.0 })))?;
    let edge = n.edge_at(copies, Point3 { x: 34.0 + 2.0 * e.grow, y: 0.0, z: 4.0 });
    Ok(OnCopy { body: copies, edge })
}

/// The chain of a fillet after a pattern.
fn fillet_after_a_pattern(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let OnCopy { body, edge } = second_copy_edge(n, e)?;
    n.on(body, fillet(vec![edge], 1.5))?;
    Ok(())
}

/// The chain of a chamfer after a pattern.
fn chamfer_after_a_pattern(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let OnCopy { body, edge } = second_copy_edge(n, e)?;
    n.on(body, chamfer(vec![edge], 1.2))?;
    Ok(())
}

/// The chain of a split of a mirror.
fn split_of_a_mirror(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 18.0, y: 12.0, z: 10.0 }, e)?;
    let both = n.on(body, mirror(level(0.0)))?;
    n.on(both, split(plane(Point3 { x: 9.0, y: 0.0, z: 0.0 }, Unit3::X), 2))?;
    Ok(())
}

/// The chain of an array of an array.
fn array_of_an_array(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 10.0, y: 8.0, z: 6.0 }, e)?;
    let first = n.on(body, pattern(row(2, Vec3 { x: 15.0 + e.grow, y: 0.0, z: 0.0 })))?;
    n.on(first, pattern(row(3, Vec3 { x: 0.0, y: 12.0, z: 0.0 })))?;
    Ok(())
}

/// The chain of a mirror of an array.
fn mirror_of_an_array(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 9.0, y: 7.0, z: 5.0 }, e)?;
    let copies = n.on(body, pattern(row(3, Vec3 { x: 14.0 + e.grow, y: 0.0, z: 0.0 })))?;
    n.on(copies, mirror(plane(Point3::ORIGIN, Unit3::Y)))?;
    Ok(())
}

/// The chain of an array of a split piece.
fn array_of_a_split_piece(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 24.0, y: 16.0, z: 10.0 }, e)?;
    let halves = n.on(body, split(plane(Point3 { x: 12.0, y: 0.0, z: 0.0 }, Unit3::X), 2))?;
    let piece = n.on(halves, take(0))?;
    n.on(piece, pattern(row(3, Vec3 { x: 0.0, y: 20.0, z: 0.0 })))?;
    Ok(())
}

/// The chain of a threaded shaft.
fn threaded_shaft(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let shaft = n.make(bar_of(Round { radius: 8.0, length: 40.0 + e.grow }))?;
    n.on(shaft, thread(Point3::ORIGIN, Round { radius: 8.0, length: 20.0 }))?;
    Ok(())
}

/// The chain of holes from sketch points.
fn holes_from_points(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let base = n.stock(Vec3 { x: 30.0, y: 20.0, z: 10.0 }, e)?;
    let sites: Vec<_> =
        [Point3 { x: 6.0, y: 6.0, z: 10.0 }, Point3 { x: 15.0, y: 14.0, z: 10.0 }, Point3 { x: 24.0, y: 6.0, z: 10.0 }]
            .iter()
            .map(|p| site(*p, Unit3::Z))
            .collect();
    n.on(base, holes(&sites, 4.0, 300))?;
    Ok(())
}

/// The chain of a thread on a tube.
fn thread_on_a_tube(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let outer = n.make(bar_of(Round { radius: 10.0, length: 30.0 + e.grow }))?;
    let inner = n.make(bar_of(Round { radius: 6.0, length: 40.0 + e.grow }))?;
    let tube = n.on(outer, boolean(inner, Joining::Cut))?;
    n.on(tube, thread(Point3::ORIGIN, Round { radius: 10.0, length: 15.0 }))?;
    Ok(())
}

/// The chain of holes on a revolve.
fn holes_on_a_revolve(n: &mut Named, e: Edit) -> Result<(), Broke> {
    // a disc of R20, 10 thick along Y, drilled into its face at y = 10
    let disc = n.ring(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 20.0, y: 10.0 } }, 360.0, e)?;
    let sites: Vec<_> = [Point3 { x: 10.0, y: 10.0, z: 0.0 }, Point3 { x: -10.0, y: 10.0, z: 0.0 }]
        .iter()
        .map(|p| site(*p, Unit3::Y))
        .collect();
    n.on(disc, holes(&sites, 3.0, 300))?;
    Ok(())
}

/// The chain of a thread after a split.
fn thread_after_a_split(n: &mut Named, e: Edit) -> Result<(), Broke> {
    // the groove runs over both halves, so it cuts whichever the piece taken is
    let shaft = n.make(bar_of(Round { radius: 9.0, length: 50.0 + e.grow }))?;
    let halves = n.on(shaft, split(level(25.0), 2))?;
    let piece = n.on(halves, take(0))?;
    n.on(piece, thread(Point3::ORIGIN, Round { radius: 9.0, length: 48.0 }))?;
    Ok(())
}

/// The chain of an array after a thread.
fn array_after_a_thread(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let shaft = n.make(bar_of(Round { radius: 6.0, length: 26.0 + e.grow }))?;
    let threaded = n.on(shaft, thread(Point3::ORIGIN, Round { radius: 6.0, length: 14.0 }))?;
    n.on(threaded, pattern(row(3, Vec3 { x: 20.0, y: 0.0, z: 0.0 })))?;
    Ok(())
}

/// The chain of a thread on an array copy.
fn thread_on_a_copy(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let shaft = n.make(bar_of(Round { radius: 6.0, length: 24.0 + e.grow }))?;
    let copies = n.on(shaft, pattern(row(2, Vec3 { x: 20.0, y: 0.0, z: 0.0 })))?;
    n.on(copies, thread(Point3 { x: 20.0, y: 0.0, z: 0.0 }, Round { radius: 6.0, length: 12.0 }))?;
    Ok(())
}

/// The chain of a split across a thread.
fn split_across_a_thread(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let shaft = n.make(bar_of(Round { radius: 8.0, length: 40.0 + e.grow }))?;
    let threaded = n.on(shaft, thread(Point3::ORIGIN, Round { radius: 8.0, length: 24.0 }))?;
    n.on(threaded, split(level(12.0), 2))?;
    Ok(())
}

/// The chain of a mirrored thread.
fn mirrored_thread(n: &mut Named, e: Edit) -> Result<(), Broke> {
    // the image stands beside the shaft, its groove of the other hand
    let shaft = n.make(bar_of(Round { radius: 7.0, length: 30.0 + e.grow }))?;
    let threaded = n.on(shaft, thread(Point3::ORIGIN, Round { radius: 7.0, length: 4.0 }))?;
    n.on(threaded, mirror(plane(Point3 { x: 10.0, y: 0.0, z: 0.0 }, Unit3::X)))?;
    Ok(())
}

/// The chain of holes through a loft.
fn holes_through_a_loft(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let sections = [Section { height: 0.0, radius: 30.0 + e.grow }, Section { height: 16.0, radius: 18.0 }];
    let body = n.make(loft_of_circles(&sections))?;
    let sites: Vec<_> = [Point3 { x: 8.0, y: 0.0, z: 16.0 }, Point3 { x: -8.0, y: 0.0, z: 16.0 }]
        .iter()
        .map(|p| site(*p, Unit3::Z))
        .collect();
    n.on(body, holes(&sites, 4.0, 300))?;
    Ok(())
}

#[test]
fn patterns_and_mirrors_hold_the_bar_of_the_naming() {
    let faults = hold(&PATTERNS);
    assert!(faults.is_empty(), "\nPATTERNS BELOW THE BAR ({}):\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn threads_and_holes_hold_the_bar_of_the_naming() {
    let faults = hold(&THREADS);
    assert!(faults.is_empty(), "\nTHREADS AND HOLES BELOW THE BAR ({}):\n{}", faults.len(), faults.join("\n"));
}
