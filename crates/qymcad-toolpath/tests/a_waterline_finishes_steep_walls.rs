//! A WATERLINE FINISHES EVERY STEEP WALL AND CUTS INTO NONE, over a table of parts - a post, a drafted pocket, a ring,
//! a dome, a bowl, a bore, an overhang, a terrace - and every cutter, direction, lead and way between levels: no move
//! goes into the part, read against the triangles laid as points; every place of a wall steep enough the cutter can
//! stand at is within the ridge asked; the material stands on the side of the motion the direction asks, round an outer
//! wall and in a cavity alike; the same job asked twice is the same path.
//!
//! Reported behaviour: a waterline cuts into the walls of inner cavities.

use proptest::prelude::*;
use qymcad_math::{Angle, Length, Point2, Point3, Span2};
use qymcad_toolpath::{
    Between, Direction, DownBy, Dropped, EndMill, Entry, EntrySlope, Heights, HeightsSpec, Lead, LeadSize, Leads,
    Leave, MoveKind, Scallop, SlopeEnds, SlopeRange, SpindleTurn, StepDown, Surface, Toolpath, WaterlineJob,
    WaterlineRefusal,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
#[path = "common/parts.rs"]
mod parts;

const RIDGE: f64 = 0.05;
/// How near a path is laid, and what the points of the part and of the path miss between them.
const NEAR: f64 = 0.03;

/// How a part is cut.
#[derive(Clone, Copy, Debug)]
struct How {
    tool: EndMill,
    from: f64,
    direction: Direction,
    between: Between,
    lead: Option<f64>,
}

fn job<'a>(surface: &'a Surface, floors: &'a [f64], how: How) -> WaterlineJob<'a> {
    let lead = how.lead.map_or(Lead::Direct, |r| Lead::Arc(LeadSize::new(Length::mm(r)).expect("a lead")));
    let low = surface.span().min.z.min(-0.5);
    WaterlineJob {
        over: Dropped::new(surface, parts::form(how.tool), Leave::NONE).expect("a cutter"),
        window: Span2 { min: Point2 { x: -26.13, y: -26.07 }, max: Point2 { x: 26.11, y: 26.17 } },
        floors,
        heights: Heights::new(HeightsSpec { clearance: 15.0, retract: 5.0, top: 0.0, bottom: low }).expect("heights"),
        down: DownBy::Scallop {
            scallop: Scallop::new(Length::mm(RIDGE)).expect("a ridge"),
            most: StepDown::new(Length::mm(1.0)).expect("a step"),
        },
        slopes: SlopeRange::new(SlopeEnds { from: Angle::degrees(how.from), to: Angle::degrees(90.0) })
            .expect("slopes"),
        overlap: Length::mm(0.5),
        tolerance: Length::mm(0.01),
        entry: Entry::Ramp(EntrySlope::DEFAULT),
        leads: Leads { lead_in: lead, lead_out: lead },
        between: how.between,
        low_within: Length::mm(6.0),
        feeds: kit::feeds(),
        direction: how.direction,
        spindle: SpindleTurn::Clockwise,
    }
}

/// The level faces of a part, from the top down.
fn floors(part: &parts::Part) -> Vec<f64> {
    let level = part.triangles.iter().filter(|one| one.area_vector().unit().is_some_and(|n| n.get().z.abs() > 0.9999));
    let mut floors: Vec<f64> = level.map(|one| one.corners[0].z).collect();
    floors.sort_by(|a, b| b.total_cmp(a));
    floors.dedup();
    floors
}

/// The farthest a steep place of the part stands from the cutter all along the path, of those it can stand at.
fn left_most(path: &Toolpath, part: &parts::Part, how: How, bottom: f64) -> Option<parts::Off> {
    let tool = how.tool;
    let (radius, corner) = (tool.radius().mm, tool.corner().mm);
    let skin = parts::skin(&part.triangles, 0.5);
    let near = parts::Bins::of(radius, parts::skin(&part.triangles, 0.25), |one| one.at.flat());
    let tips = parts::Bins::of(radius + 0.5, kit::tips(path, &[MoveKind::Cut], 0.1), |tip| tip.flat());
    let mut most: Option<parts::Off> = None;
    for place in skin {
        let slope = place.faces.z.clamp(-1.0, 1.0).acos().to_degrees();
        if slope < how.from + 3.0 {
            continue;
        }
        // where the tip stands touching the place
        let flat = place.faces.x.hypot(place.faces.y);
        let out = (radius - corner) / flat + corner;
        let tip = Point3 {
            x: place.at.x + place.faces.x * out,
            y: place.at.y + place.faces.y * out,
            z: place.at.z - corner * (1.0 - place.faces.z),
        };
        if tip.z < bottom - 1e-6 || tip.z > -1.05 {
            continue;
        }
        if near.about(tip.flat()).any(|one| parts::inside(tip, tool, one.at) > 0.005) {
            continue;
        }
        let off =
            tips.about(place.at.flat()).map(|tip| -parts::inside(*tip, tool, place.at)).fold(f64::INFINITY, f64::min);
        if most.is_none_or(|most| off > most.by) {
            most = Some(parts::Off { by: off, at: place.at });
        }
    }
    most
}

fn hows() -> Vec<How> {
    let ball = How {
        tool: parts::mill(parts::Nose { radius: 2.0, corner: 2.0 }),
        from: 40.0,
        direction: Direction::Climb,
        between: Between::StayDown,
        lead: Some(1.0),
    };
    let cornered = How {
        tool: parts::mill(parts::Nose { radius: 3.0, corner: 1.0 }),
        direction: Direction::Conventional,
        between: Between::Lift,
        ..ball
    };
    vec![ball, cornered, How { tool: parts::mill(parts::Nose { radius: 2.0, corner: 0.0 }), lead: None, ..ball }]
}

/// `name` is cut into nowhere, and every steep wall of it finished to the ridge.
fn is_finished(name: &str) {
    for part in parts::parts().into_iter().filter(|part| part.name == name) {
        let surface = Surface::of(&part.triangles).expect("a part");
        let floors = floors(&part);
        for how in hows() {
            let job = job(&surface, &floors, how);
            let path = job.toolpath(&|| false).unwrap_or_else(|refused| panic!("{name} {how:?}: {refused:?}"));
            let parts::Off { by: deep, at } = parts::deepest(&path, how.tool, &part.triangles).expect("a path");
            assert!(deep <= NEAR, "{name} {how:?}: the part is cut {deep} deep at {at:?}");
            let left = left_most(&path, &part, how, job.heights.bottom());
            let parts::Off { by: left, at } = left.unwrap_or_else(|| panic!("{name} {how:?}: no steep place weighed"));
            assert!(left <= RIDGE + 0.01, "{name} {how:?}: {left} left at {at:?}");
            assert_eq!(path, job.toolpath(&|| false).expect("again"), "{name}: two paths of one job");
        }
    }
}

#[test]
fn the_walls_of_a_post_are_finished_to_the_ridge_and_not_cut_into() {
    is_finished("post");
}

#[test]
fn the_walls_of_a_drafted_pocket_are_finished_to_the_ridge_and_not_cut_into() {
    is_finished("drafted pocket");
}

#[test]
fn the_walls_of_a_ring_are_finished_to_the_ridge_and_not_cut_into() {
    is_finished("ring");
}

#[test]
fn the_walls_of_a_dome_are_finished_to_the_ridge_and_not_cut_into() {
    is_finished("dome");
}

#[test]
fn the_walls_of_a_bowl_are_finished_to_the_ridge_and_not_cut_into() {
    is_finished("bowl");
}

#[test]
fn the_walls_of_a_bore_are_finished_to_the_ridge_and_not_cut_into() {
    is_finished("bore");
}

#[test]
fn the_walls_of_an_undercut_are_finished_to_the_ridge_and_not_cut_into() {
    is_finished("undercut");
}

#[test]
fn the_walls_of_a_terrace_are_finished_to_the_ridge_and_not_cut_into() {
    is_finished("terrace");
}

#[test]
fn the_material_stands_on_the_side_the_direction_asks_round_outer_walls_and_cavities_alike() {
    for part in parts::parts() {
        let surface = Surface::of(&part.triangles).expect("a part");
        let floors = floors(&part);
        for how in hows() {
            let dropped = Dropped::new(&surface, parts::form(how.tool), Leave::NONE).expect("a cutter");
            let path = job(&surface, &floors, how).toolpath(&|| false).expect("a path");
            let mut wrong = 0_u32;
            let mut all = 0_u32;
            for leg in path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut) {
                let Some(course) = leg.course().filter(|course| course.length() > 0.05) else { continue };
                let Some(way) = (course.at(0.51).flat() - course.at(0.49).flat()).unit() else { continue };
                let at = course.at(0.5).flat();
                let high = |side: f64| dropped.rest(at + way.left().get() * side).map_or(-1e3, |rest| rest.z);
                let (left, right) = (high(0.05), high(-0.05));
                let material_right = how.direction == Direction::Climb;
                all += 1;
                wrong += u32::from((right > left) != material_right);
            }
            assert!(wrong * 50 <= all, "{} {how:?}: {wrong} of {all} cuts the wrong way round", part.name);
        }
    }
}

#[test]
fn only_the_steep_part_of_a_dome_is_cut_and_a_flat_part_is_refused_by_words() {
    let parts = parts::parts();
    let dome = parts.iter().find(|part| part.name == "dome").expect("the dome");
    let surface = Surface::of(&dome.triangles).expect("a part");
    let floors = floors(dome);
    let how = How {
        tool: parts::mill(parts::Nose { radius: 2.0, corner: 2.0 }),
        from: 60.0,
        direction: Direction::Climb,
        between: Between::StayDown,
        lead: None,
    };
    let path = job(&surface, &floors, how).toolpath(&|| false).expect("a path");
    // the slope of a dome of radius 10 at the touch, read off how high it stands over the middle
    let highest = kit::tips(&path, &[MoveKind::Cut], 0.5).iter().map(|tip| tip.z).fold(f64::NEG_INFINITY, f64::max);
    let steepest_top = -10.0 + 12.0 * 60.0_f64.to_radians().cos() - 2.0;
    assert!((highest - steepest_top).abs() < 1.0, "cut up to {highest}, 60 deg stands at {steepest_top}");
    let mut plate = Vec::new();
    parts::frame(&mut plate, [Point3 { x: 20.0, y: 20.0, z: -3.0 }, Point3 { x: 0.0, y: 0.0, z: -3.0 }]);
    let plate = Surface::of(&plate).expect("a plate");
    let refused = job(&plate, &[-3.0], how).toolpath(&|| false);
    // the edge of the plate is an upright wall of no height: nothing under it to touch
    assert!(matches!(refused, Err(WaterlineRefusal::NothingSteep { .. })), "{refused:?}");
    // a block eight over the zero, the cutter feeding from five
    let mut block = Vec::new();
    parts::frame(&mut block, [Point3 { x: 9.0, y: 9.0, z: 8.0 }, Point3 { x: 9.0, y: 9.0, z: -3.0 }]);
    parts::frame(&mut block, [Point3 { x: 9.0, y: 9.0, z: 8.0 }, Point3 { x: 0.0, y: 0.0, z: 8.0 }]);
    let block = Surface::of(&block).expect("a block");
    let low = job(&block, &[8.0], how).toolpath(&|| false);
    assert!(matches!(low, Err(WaterlineRefusal::PartOverRetract { .. })), "{low:?}");
}

#[test]
fn asked_to_stay_down_the_cutter_rises_once_a_wall() {
    for part in parts::parts() {
        let surface = Surface::of(&part.triangles).expect("a part");
        let floors = floors(&part);
        let how = |between| How {
            tool: parts::mill(parts::Nose { radius: 2.0, corner: 2.0 }),
            from: 40.0,
            direction: Direction::Climb,
            between,
            lead: Some(1.0),
        };
        let low = kit::rises(&job(&surface, &floors, how(Between::StayDown)).toolpath(&|| false).expect("a path"));
        let high = kit::rises(&job(&surface, &floors, how(Between::Lift)).toolpath(&|| false).expect("a path"));
        assert!(low <= 6 && high > 2 * low, "{}: {low} rises staying down, {high} lifting", part.name);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    #[test]
    fn a_drafted_pocket_with_a_drafted_island_is_never_cut_into(
        lean in 0.0_f64..6.0, deep in 3.0_f64..12.0, island in 1.0_f64..5.0, radius in 1.0_f64..3.0, round in 0.0_f64..1.0,
        from in 10.0_f64..70.0, climb in any::<bool>(),
    ) {
        let mut triangles = Vec::new();
        let at = |x: f64, y: f64, z: f64| Point3 { x, y, z };
        parts::frame(&mut triangles, [at(20.0, 20.0, 0.0), at(16.0, 15.0, 0.0)]);
        parts::frame(&mut triangles, [at(16.0, 15.0, 0.0), at(16.0 - lean, 15.0 - lean, -deep)]);
        parts::frame(&mut triangles, [at(16.0 - lean, 15.0 - lean, -deep), at(island + 0.5, island, -deep)]);
        parts::frame(&mut triangles, [at(island + 0.5, island, -deep), at(island, island * 0.8, 0.0)]);
        parts::frame(&mut triangles, [at(island, island * 0.8, 0.0), at(0.0, 0.0, 0.0)]);
        let part = parts::Part { name: "pocket with an island", triangles };
        let surface = Surface::of(&part.triangles).expect("a part");
        let direction = if climb { Direction::Climb } else { Direction::Conventional };
        let tool = parts::mill(parts::Nose { radius, corner: radius * round });
        let how = How { tool, from, direction, between: Between::StayDown, lead: Some(0.7) };
        let floors = [0.0, -deep];
        let mut job = job(&surface, &floors, how);
        job.down = DownBy::Step(StepDown::new(Length::mm(1.0)).expect("a step"));
        let path = job.toolpath(&|| false).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
        let parts::Off { by: deep, at } = parts::deepest(&path, tool, &part.triangles).expect("a path");
        prop_assert!(deep <= NEAR, "cut {} deep at {:?}", deep, at);
    }
}

#[test]
fn a_waterline_is_the_same_on_any_number_of_threads() {
    let parts = parts::parts();
    let ring = parts.iter().find(|part| part.name == "ring").expect("the ring");
    let floors = floors(ring);
    for how in hows() {
        kit::same_on_threads(&ring.triangles, kit::Tries::Alike, |surface, stopped| {
            job(surface, &floors, how).toolpath(stopped)
        });
    }
}
