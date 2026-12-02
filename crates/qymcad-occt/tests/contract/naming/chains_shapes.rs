//! THE BAR HOLDS ON OTHER GEOMETRY THAN THE FAMILIAR: parts of revolution, sweeps, lofts, a tube cut by a body, a boss
//! on a face, a partial turn, a cut through, a tilted split, and the blends and drafts on what those leave. Every part
//! is held to the bar of the naming on every landing, built again with no edit names alike, and built with its first
//! body 1.5 longer every later step picks what it picked, under the same name.

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    Combine, FaceRole, Joining, LoftAsk, LoftResult, LoftWalls, PlacedWire, PrismReach, SweepAsk, SweepPath, Way, Work,
};
use qymcad_math::{Frame3, Point2, Point3, Span2, Unit3, Vec3};

use super::kit::{
    Broke, Chain, Edit, Made, Named, Round, Section, bar_of, boolean, chamfer, circle, draft, drawn, fillet, flat_at,
    hold, loft_of_circles, looks, plane, prism, prism_on, radius_of, rect_profile, region, split, take,
};
use crate::contract::fixture::level;
use crate::contract::merges::up;

/// The Z direction.
const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

/// The chains of the shapes: one row per released check.
const SHAPES: [Chain; 10] = [
    Chain { name: "a revolved part", build: revolved_part },
    Chain { name: "a swept body", build: swept_body },
    Chain { name: "a lofted body", build: lofted_body },
    Chain { name: "a tube cut by a body", build: tube_cut_by_a_body },
    Chain { name: "a boss on a face", build: boss_on_a_face },
    Chain { name: "a partial revolve", build: partial_revolve },
    Chain { name: "a through cut", build: through_cut },
    Chain { name: "a split by a tilted plane", build: tilted_split },
    Chain { name: "a three section loft", build: three_section_loft },
    Chain { name: "a loft between unlike sections", build: unlike_loft },
];

/// The chains of the edges: one row per released check.
const EDGES: [Chain; 6] = [
    Chain { name: "a drafted part", build: drafted_part },
    Chain { name: "a fillet on a revolve", build: fillet_on_a_revolve },
    Chain { name: "a draft on a revolve", build: draft_on_a_revolve },
    Chain { name: "a fillet on a split-born edge", build: fillet_on_a_split_edge },
    Chain { name: "a draft on a boolean-born face", build: draft_on_a_pocket },
    Chain { name: "a chamfer on a loft edge", build: chamfer_on_a_loft },
];

/// The chain of a revolved part.
fn revolved_part(n: &mut Named, e: Edit) -> Result<(), Broke> {
    n.ring(Span2 { min: Point2 { x: 10.0, y: 0.0 }, max: Point2 { x: 20.0, y: 15.0 } }, 360.0, e)?;
    Ok(())
}

/// The chain of a swept body.
fn swept_body(n: &mut Named, e: Edit) -> Result<(), Broke> {
    // a circle of R3 on XY carried along a line of the XZ plane, 40 up
    let profile = drawn(Frame3::WORLD, vec![region(circle(Point2 { x: 0.0, y: 0.0 }, 3.0, 100), 150)]);
    let side = Frame3 { origin: Point3::ORIGIN, x: Unit3::X, y: Unit3::Z };
    let line = Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 0.0, y: 40.0 + e.grow } });
    let path = SweepPath::Sketch { path: PlacedWire { plane: side, wire: encode_curves(&[line]) } };
    let work = Work::Sweep(SweepAsk { profiles: profile.profiles, path, combine: Combine::NewBody });
    n.make(Made { work, sources: profile.sources })?;
    Ok(())
}

/// The chain of a lofted body.
fn lofted_body(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let sections = [Section { height: 0.0, radius: 10.0 + e.grow }, Section { height: 20.0, radius: 5.0 }];
    n.make(loft_of_circles(&sections))?;
    Ok(())
}

/// The chain of a tube cut by a body.
fn tube_cut_by_a_body(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let outer = n.make(bar_of(Round { radius: 12.0 + e.grow, length: 30.0 }))?;
    let inner = n.make(bar_of(Round { radius: 7.0, length: 40.0 }))?;
    n.on(outer, boolean(inner, Joining::Cut))?;
    Ok(())
}

/// The chain of a boss on a face.
fn boss_on_a_face(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let base = n.stock(Vec3 { x: 30.0, y: 20.0, z: 10.0 }, e)?;
    n.face_by(base, &|f| looks(f, UP).then_some(-f.at.z)).ok_or(Broke::Missing("the top"))?;
    let boss = drawn(flat_at(10.0), vec![region(circle(Point2 { x: 15.0, y: 10.0 }, 5.0, 200), 250)]);
    n.on(base, prism_on(boss, up(8.0), Combine::Add))?;
    Ok(())
}

/// The chain of a partial revolve.
fn partial_revolve(n: &mut Named, e: Edit) -> Result<(), Broke> {
    n.ring(Span2 { min: Point2 { x: 8.0, y: 0.0 }, max: Point2 { x: 16.0, y: 12.0 } }, 120.0, e)?;
    let faces = n.last().built.faces().len();
    if faces < 5 { Err(Broke::Missing("the end caps of a sector")) } else { Ok(()) }
}

/// The chain of a through cut.
fn through_cut(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let base = n.stock(Vec3 { x: 30.0, y: 20.0, z: 10.0 }, e)?;
    let window = drawn(flat_at(10.0), vec![region(circle(Point2 { x: 15.0, y: 10.0 }, 4.0, 200), 250)]);
    n.on(base, prism_on(window, PrismReach::ThroughAll { way: Way::BothWays }, Combine::Cut))?;
    Ok(())
}

/// The chain of a split by a tilted plane.
fn tilted_split(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let base = n.stock(Vec3 { x: 24.0, y: 18.0, z: 12.0 }, e)?;
    let normal = Vec3 { x: 1.0, y: 1.0, z: 1.0 }.unit().ok_or(Broke::Missing("the normal"))?;
    n.on(base, split(plane(Point3 { x: 12.0, y: 9.0, z: 6.0 }, normal), 2))?;
    Ok(())
}

/// The chain of a three section loft.
fn three_section_loft(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let sections = [
        Section { height: 0.0, radius: 10.0 + e.grow },
        Section { height: 12.0, radius: 4.0 },
        Section { height: 24.0, radius: 9.0 },
    ];
    n.make(loft_of_circles(&sections))?;
    Ok(())
}

/// The chain of a loft between unlike sections.
fn unlike_loft(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let round = Curve::Round(qymcad_curve2::Arc2 {
        centre: Point2 { x: 0.0, y: 0.0 },
        radius: 9.0 + e.grow,
        start: qymcad_math::Angle::ZERO,
        sweep: qymcad_curve2::Sweep::Whole,
    });
    let square =
        crate::contract::fixture::rectangle(Span2 { min: Point2 { x: -6.0, y: -6.0 }, max: Point2 { x: 6.0, y: 6.0 } });
    let sections = vec![
        PlacedWire { plane: flat_at(0.0), wire: encode_curves(&[round]) },
        PlacedWire { plane: flat_at(18.0), wire: square },
    ];
    let result = LoftResult::Solid { combine: Combine::NewBody };
    n.make(Made::plain(Work::Loft(LoftAsk { sections, walls: LoftWalls::Smooth, result, path: None })))?;
    Ok(())
}

/// The chain of a drafted part.
fn drafted_part(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 20.0, y: 14.0, z: 9.0 }, e)?;
    let sides = n.faces_where(body, &|f| f.normal.get().z.abs() < 0.1);
    n.on(body, draft(sides, 5.0, level(0.0)))?;
    Ok(())
}

/// The chain of a fillet on a revolve.
fn fillet_on_a_revolve(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let ring = n.ring(Span2 { min: Point2 { x: 6.0, y: 0.0 }, max: Point2 { x: 16.0, y: 14.0 } }, 360.0, e)?;
    let rim = n.edge_by(ring, &|x| radius_of(x).map(|r| -r)).ok_or(Broke::Missing("a round edge"))?;
    n.on(ring, fillet(vec![rim], 1.5))?;
    Ok(())
}

/// The chain of a draft on a revolve.
fn draft_on_a_revolve(n: &mut Named, e: Edit) -> Result<(), Broke> {
    // the outer round face tilted about the end of the ring at y = 0
    let ring = n.ring(Span2 { min: Point2 { x: 6.0, y: 0.0 }, max: Point2 { x: 14.0, y: 20.0 } }, 360.0, e)?;
    let outer = n
        .face_by(ring, &|f| (f.normal.get().y.abs() < 0.1).then(|| -f.at.x.hypot(f.at.z)))
        .ok_or(Broke::Missing("the outer round face"))?;
    n.on(ring, draft(vec![outer], 3.0, plane(Point3::ORIGIN, Unit3::Y)))?;
    Ok(())
}

/// The chain of a fillet on a split-born edge.
fn fillet_on_a_split_edge(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let body = n.stock(Vec3 { x: 28.0, y: 18.0, z: 12.0 }, e)?;
    let halves = n.on(body, split(plane(Point3 { x: 14.0, y: 0.0, z: 0.0 }, Unit3::X), 2))?;
    let piece = n.on(halves, take(0))?;
    let section = n
        .edge_by(piece, &|x| ((x.edge.middle.x - 14.0).abs() < 1e-6).then_some(x.edge.middle.z))
        .ok_or(Broke::Missing("an edge of the section"))?;
    n.on(piece, fillet(vec![section], 1.5))?;
    let blends = Named::told_faces(n.last()).values().filter(|f| f.role == FaceRole::Blend).count();
    if blends == 1 { Ok(()) } else { Err(Broke::Missing("one surface of the rounding of the section edge")) }
}

/// The chain of a draft on a boolean-born face.
fn draft_on_a_pocket(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let base = n.stock(Vec3 { x: 34.0, y: 24.0, z: 14.0 }, e)?;
    let pocket = rect_profile(Span2 { min: Point2 { x: 8.0, y: 6.0 }, max: Point2 { x: 26.0, y: 18.0 } }, 200);
    let cutter = n.make(prism(pocket, up(8.0)))?;
    let cut = n.on(base, boolean(cutter, Joining::Cut))?;
    let walls = n.faces_where(cut, &|f| {
        f.normal.get().z.abs() < 0.1 && f.at.x > 7.0 && f.at.x < 27.0 && f.at.y > 5.0 && f.at.y < 19.0
    });
    if walls.len() != 4 {
        return Err(Broke::Missing("the four walls of the pocket"));
    }
    n.on(cut, draft(walls, 4.0, level(14.0)))?;
    Ok(())
}

/// The chain of a chamfer on a loft edge.
fn chamfer_on_a_loft(n: &mut Named, e: Edit) -> Result<(), Broke> {
    let sections = [Section { height: 0.0, radius: 30.0 + e.grow }, Section { height: 14.0, radius: 16.0 }];
    let body = n.make(loft_of_circles(&sections))?;
    let rim = n
        .edge_by(body, &|x| ((x.edge.middle.z - 14.0).abs() < 1e-6).then_some(0.0))
        .ok_or(Broke::Missing("the top rim of the loft"))?;
    n.on(body, chamfer(vec![rim], 1.2))?;
    Ok(())
}

#[test]
fn other_shapes_hold_the_bar_of_the_naming() {
    let faults = hold(&SHAPES);
    assert!(faults.is_empty(), "\nSHAPES BELOW THE BAR ({}):\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn blends_and_drafts_on_other_shapes_hold_the_bar_of_the_naming() {
    let faults = hold(&EDGES);
    assert!(faults.is_empty(), "\nEDGES BELOW THE BAR ({}):\n{}", faults.len(), faults.join("\n"));
}
