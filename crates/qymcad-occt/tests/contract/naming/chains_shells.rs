//! THE BAR HOLDS THROUGH WALLS: a shell before and after a pattern, on a revolve, on a split piece, on a shell, on a
//! loft, on a union and after a draft; a union of two shells, a split of a shell, holes through a shell, a bevel of a
//! rim edge a shell made, a draft of a shelled revolve. Every part is held to the bar of the naming on every landing,
//! built again with no edit names alike, and built with its first body 1.5 longer every later step picks what it
//! picked, under the same name.

use qymcad_kernel_port::{FaceInfo, Joining, NameId};
use qymcad_math::{Point2, Point3, Span2, Unit3, Vec3};

use super::kit::{
    Broke, Chain, Edit, Named, Section, boolean, chamfer, draft, hold, holes, loft_of_circles, looks, pattern, plane,
    prism, rect_profile, row, shell, site, split, take, turns,
};
use crate::contract::fixture::level;
use crate::contract::merges::up;

/// The Z direction.
const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

/// The chains of the walls: one row per released check.
const SHELLS: [Chain; 16] = [
    Chain { name: "a shelled and patterned part", build: shelled_then_patterned },
    Chain { name: "a shelled revolve", build: shelled_revolve },
    Chain { name: "a shell after a pattern", build: shell_after_a_pattern },
    Chain { name: "a shell after a split", build: shell_after_a_split },
    Chain { name: "a pattern after a shelled revolve", build: pattern_after_a_shelled_revolve },
    Chain { name: "a shell after a shell", build: shell_after_a_shell },
    Chain { name: "a shell on each of three pieces", build: shell_on_three_pieces },
    Chain { name: "a body boolean of two shells", build: union_of_two_shells },
    Chain { name: "a split of a shell", build: split_of_a_shell },
    Chain { name: "holes through a shell", build: holes_through_a_shell },
    Chain { name: "a shell after a body boolean", build: shell_after_a_union },
    Chain { name: "a shell on a loft", build: shell_on_a_loft },
    Chain { name: "a chamfer on a shell-born edge", build: chamfer_on_a_rim },
    Chain { name: "a shell after a draft", build: shell_after_a_draft },
    Chain { name: "a draft on a shelled revolve", build: draft_on_a_shelled_revolve },
    Chain { name: "a shell over a varying rounding", build: shell_over_a_varying_rounding },
];

/// The topmost face of `body` looking up.
fn top(n: &mut Named, body: u64) -> Result<NameId, Broke> {
    n.face_by(body, &|f| looks(f, UP).then_some(-f.at.z)).ok_or(Broke::Missing("the top"))
}

/// Every face of `body` looking up at the height of its topmost.
fn tops(n: &mut Named, body: u64) -> Vec<NameId> {
    let height = n.k.faces(body).iter().filter(|f| looks(f, UP)).map(|f| f.at.z).fold(f64::MIN, f64::max);
    n.faces_where(body, &|f: &FaceInfo| looks(f, UP) && (f.at.z - height).abs() < 1e-6)
}

/// The end face of a ring along Y standing at `y`.
fn end_at(n: &mut Named, body: u64, y: f64) -> Result<NameId, Broke> {
    n.face_by(body, &|f| (f.normal.get().y.abs() > 0.99 && (f.at.y - y).abs() < 1e-6).then_some(0.0))
        .ok_or(Broke::Missing("the end of the ring"))
}

/// The chain of a shell over a varying rounding: a block of 20 whose upright edge at its far corner is rounded R1 at
/// the bottom to R3 at the top, walled 2 inward from its top; the face of the inner rounding, where the rounding was
/// thicker than the wall, is picked by its name - the wall of the rounding taken off, named after it.
fn shell_over_a_varying_rounding(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 20.0, y: 20.0, z: 20.0 }, e)?;
    let x = 20.0 + e.grow;
    let upright = n.edge_at(body, Point3 { x, y: 20.0, z: 10.0 });
    let radius = |z: f64, mm: f64| qymcad_kernel_port::RadiusAt {
        at: Point3 { x, y: 20.0, z },
        radius: qymcad_math::Length::mm(mm),
    };
    let work = qymcad_kernel_port::Work::Fillet(qymcad_kernel_port::FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: qymcad_kernel_port::EdgeChoice::Named { edges: vec![upright] },
        radius: qymcad_kernel_port::FilletRadius::Varied {
            default: qymcad_math::Length::mm(2.0),
            at: vec![radius(0.0, 1.0), radius(20.0, 3.0)],
            along: Vec::new(),
            transition: qymcad_kernel_port::RadiusTransition::Straight,
        },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    let sources = super::kit::picks(&[upright]);
    let rounded = n.on(body, super::kit::Step { work, intent: qymcad_kernel_port::Intent::ChangesFaces, sources })?;
    let open = top(n, rounded)?;
    let walled = n.on(rounded, shell(vec![open], 2.0))?;
    // the inner rounding: a curved face inside the cavity, near the far upright corner
    n.face_by(walled, &|f| {
        (f.kind != qymcad_kernel_port::SurfaceKind::Plane && f.at.x < x - 1.5 && f.at.x > x - 4.0).then_some(-f.at.z)
    })
    .ok_or(Broke::Missing("the inner rounding"))?;
    Ok(())
}

/// The chain of a shelled and patterned part.
fn shelled_then_patterned(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 30.0, y: 20.0, z: 12.0 }, e)?;
    let open = top(n, body)?;
    let walled = n.on(body, shell(vec![open], 2.0))?;
    n.on(walled, pattern(turns(4, 360.0)))?;
    Ok(())
}

/// The chain of a shelled revolve.
fn shelled_revolve(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let ring = n.ring(Span2 { min: Point2 { x: 6.0, y: 0.0 }, max: Point2 { x: 14.0, y: 18.0 } }, 360.0, e)?;
    let open = end_at(n, ring, 18.0)?;
    n.on(ring, shell(vec![open], 1.5))?;
    Ok(())
}

/// The chain of a shell after a pattern.
fn shell_after_a_pattern(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 20.0, y: 14.0, z: 9.0 }, e)?;
    let copies = n.on(body, pattern(turns(3, 300.0)))?;
    let open = tops(n, copies);
    n.on(copies, shell(open, 1.5))?;
    Ok(())
}

/// The chain of a shell after a split.
fn shell_after_a_split(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 26.0, y: 18.0, z: 14.0 }, e)?;
    let halves = n.on(body, split(level(7.0), 2))?;
    let piece = n.on(halves, take(0))?;
    let open = top(n, piece)?;
    n.on(piece, shell(vec![open], 1.5))?;
    Ok(())
}

/// The chain of a pattern after a shelled revolve.
fn pattern_after_a_shelled_revolve(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let ring = n.ring(Span2 { min: Point2 { x: 8.0, y: 0.0 }, max: Point2 { x: 15.0, y: 16.0 } }, 360.0, e)?;
    let open = end_at(n, ring, 16.0)?;
    let walled = n.on(ring, shell(vec![open], 1.2))?;
    n.on(walled, pattern(turns(3, 270.0)))?;
    Ok(())
}

/// The chain of a shell after a shell.
fn shell_after_a_shell(n: &mut Named, e: Edit) -> Result<(), Broke> {
    // the second wall is laid on a body whose inner faces are walls already, open at its front
    let body = n.stock(Vec3 { x: 30.0, y: 22.0, z: 16.0 }, e)?;
    let open = top(n, body)?;
    let first = n.on(body, shell(vec![open], 2.0))?;
    let front = n
        .face_by(first, &|f| (f.normal.get().y < -0.99).then_some(f.at.y))
        .ok_or(Broke::Missing("the outer front wall"))?;
    n.on(first, shell(vec![front], 0.8))?;
    Ok(())
}

/// The chain of a shell on each of three pieces.
fn shell_on_three_pieces(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 12.0, y: 20.0, z: 12.0 }, e)?;
    let three = n.on(body, pattern(row(3, Vec3 { x: 15.0 + e.grow, y: 0.0, z: 0.0 })))?;
    let open = tops(n, three);
    n.on(three, shell(open, 1.5))?;
    Ok(())
}

/// The chain of a body boolean of two shells.
fn union_of_two_shells(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let a = n.stock(Vec3 { x: 26.0, y: 20.0, z: 14.0 }, e)?;
    let open_a = top(n, a)?;
    let walled_a = n.on(a, shell(vec![open_a], 2.0))?;
    let second = rect_profile(Span2 { min: Point2 { x: 14.0, y: 6.0 }, max: Point2 { x: 38.0, y: 26.0 } }, 200);
    let b = n.make(prism(second, up(12.0)))?;
    let open_b = top(n, b)?;
    let walled_b = n.on(b, shell(vec![open_b], 1.5))?;
    n.on(walled_a, boolean(walled_b, Joining::Add))?;
    Ok(())
}

/// The chain of a split of a shell.
fn split_of_a_shell(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 30.0, y: 18.0, z: 12.0 }, e)?;
    let open = top(n, body)?;
    let walled = n.on(body, shell(vec![open], 2.0))?;
    n.on(walled, split(plane(Point3 { x: 15.0, y: 0.0, z: 0.0 }, Unit3::X), 2))?;
    Ok(())
}

/// The chain of holes through a shell.
fn holes_through_a_shell(n: &mut Named, e: Edit) -> Result<(), Broke> {
    // drilled into the front wall, through the hollow and through the back wall
    let body = n.stock(Vec3 { x: 30.0, y: 20.0, z: 12.0 }, e)?;
    let open = top(n, body)?;
    let walled = n.on(body, shell(vec![open], 2.0))?;
    let front = Unit3::Y.reversed();
    let sites: Vec<_> = [Point3 { x: 10.0, y: 0.0, z: 6.0 }, Point3 { x: 20.0, y: 0.0, z: 6.0 }]
        .iter()
        .map(|p| site(*p, front))
        .collect();
    n.on(walled, holes(&sites, 3.0, 300))?;
    Ok(())
}

/// The chain of a shell after a body boolean.
fn shell_after_a_union(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let base = n.stock(Vec3 { x: 30.0, y: 22.0, z: 14.0 }, e)?;
    let boss = rect_profile(Span2 { min: Point2 { x: 24.0, y: 8.0 }, max: Point2 { x: 40.0, y: 16.0 } }, 200);
    let lug = n.make(prism(boss, up(14.0)))?;
    let joined = n.on(base, boolean(lug, Joining::Add))?;
    let open = tops(n, joined);
    n.on(joined, shell(open, 2.0))?;
    Ok(())
}

/// The chain of a shell on a loft.
fn shell_on_a_loft(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let sections = [Section { height: 0.0, radius: 20.0 + e.grow }, Section { height: 18.0, radius: 10.0 }];
    let body = n.make(loft_of_circles(&sections))?;
    let open = top(n, body)?;
    n.on(body, shell(vec![open], 1.5))?;
    Ok(())
}

/// The chain of a chamfer on a shell-born edge.
fn chamfer_on_a_rim(n: &mut Named, e: Edit) -> Result<(), Broke> {
    // the inner edge of the front rim: between the top of the wall and its inner face
    let body = n.stock(Vec3 { x: 26.0, y: 18.0, z: 12.0 }, e)?;
    let open = top(n, body)?;
    let walled = n.on(body, shell(vec![open], 2.0))?;
    let rim = n
        .edge_by(walled, &|x| {
            let on_top = (x.edge.middle.z - 12.0).abs() < 1e-6 && x.edge.tangent.get().x.abs() > 0.99;
            (on_top && (x.edge.middle.y - 2.0).abs() < 1e-6).then_some(0.0)
        })
        .ok_or(Broke::Missing("the inner edge of the front rim"))?;
    n.on(walled, chamfer(vec![rim], 0.6))?;
    Ok(())
}

/// The chain of a shell after a draft.
fn shell_after_a_draft(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 28.0, y: 20.0, z: 14.0 }, e)?;
    let sides = n.faces_where(body, &|f| f.normal.get().z.abs() < 0.1);
    let drafted = n.on(body, draft(sides, 4.0, level(0.0)))?;
    let open = top(n, drafted)?;
    n.on(drafted, shell(vec![open], 1.5))?;
    Ok(())
}

/// The chain of a draft on a shelled revolve.
fn draft_on_a_shelled_revolve(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let ring = n.ring(Span2 { min: Point2 { x: 10.0, y: 0.0 }, max: Point2 { x: 18.0, y: 14.0 } }, 360.0, e)?;
    let open = end_at(n, ring, 14.0)?;
    let walled = n.on(ring, shell(vec![open], 1.5))?;
    let outer = n
        .face_by(walled, &|f| (f.normal.get().y.abs() < 0.1).then(|| -f.at.x.hypot(f.at.z)))
        .ok_or(Broke::Missing("the outer round face"))?;
    n.on(walled, draft(vec![outer], 3.0, plane(Point3::ORIGIN, Unit3::Y)))?;
    Ok(())
}

#[test]
fn walls_hold_the_bar_of_the_naming() {
    let faults = hold(&SHELLS);
    assert!(faults.is_empty(), "\nWALLS BELOW THE BAR ({}):\n{}", faults.len(), faults.join("\n"));
}
