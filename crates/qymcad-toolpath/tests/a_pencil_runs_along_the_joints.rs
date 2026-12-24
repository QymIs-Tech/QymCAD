//! A PENCIL RUNS ALONG EVERY JOINT THE CUTTER DOES NOT GET INTO, ONCE, AND INTO NO PART, over a table of parts whose
//! joints are known by a formula - the foot of a post, the floor of a pocket, a groove, a fillet tighter than the
//! cutter, a dome on a plate - and every cutter: each joint is one line, as long as it is, no farther off it than the
//! tolerance; a groove whose mesh shakes is still one line; a fillet wider than the cutter is none; passes beside a
//! joint stand as far off it over the part as asked; the same job asked twice is the same path.

use std::num::NonZeroU32;

use proptest::prelude::*;
use qymcad_math::{Angle, Length, Point2, Point3, Span2, tol};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::{
    Between, CutterShape, CutterSwept, Direction, Dropped, EndMill, Heights, HeightsSpec, JointAngle, Leave, MoveKind,
    PencilJob, PencilRefusal, SidePasses, SpindleTurn, Stepover, Surface, TaperedBallSize, Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
#[expect(dead_code, reason = "each probe of the finishing of a surface takes what it needs of the parts")]
#[path = "common/parts.rs"]
mod parts;

/// How near a path is laid, and what the points of the part and of the path miss between them.
const NEAR: f64 = 0.03;

fn job(surface: &Surface, tool: EndMill) -> PencilJob<'_> {
    PencilJob {
        over: Dropped::new(surface, parts::form(tool), Leave::NONE).expect("a cutter"),
        window: Span2 { min: Point2 { x: -26.13, y: -26.07 }, max: Point2 { x: 26.11, y: 26.17 } },
        heights: Heights::new(HeightsSpec { clearance: 15.0, retract: 5.0, top: 0.0, bottom: -20.0 }).expect("heights"),
        joint: JointAngle::DEFAULT,
        shortest: Length::mm(1.0),
        beside: None,
        tolerance: Length::mm(0.01),
        between: Between::StayDown,
        low_within: Length::mm(6.0),
        feeds: kit::feeds(),
        direction: Direction::Climb,
        spindle: SpindleTurn::Clockwise,
    }
}

/// The lines cut, each the places of the tip along it.
fn lines(path: &Toolpath) -> Vec<Vec<Point3>> {
    let mut out: Vec<Vec<Point3>> = Vec::new();
    let mut cutting = false;
    for leg in path.legs() {
        let cut = leg.step.kind() == MoveKind::Cut;
        if let (true, Some(course)) = (cut, leg.course()) {
            if !cutting {
                out.push(vec![course.from()]);
            }
            if let Some(line) = out.last_mut() {
                line.push(course.to());
            }
        }
        cutting = cut;
    }
    out
}

fn length(line: &[Point3]) -> f64 {
    line.windows(2).map(|pair| pair[0].distance(pair[1])).sum()
}

/// The surface of `rings` turned about Z in 72 sides.
fn turned(rings: &[parts::Ring]) -> Vec<Triangle3> {
    parts::turned(rings, 72)
}

/// A trough along X: `half` the profile of its right side from the middle out, the left one its mirror.
fn trough(half: &[Point2]) -> Vec<Triangle3> {
    let mut out = Vec::new();
    for pair in half.windows(2) {
        for side in [1.0, -1.0] {
            let place = |x: f64, one: Point2| Point3 { x, y: one.x * side, z: one.y };
            parts::quad(
                &mut out,
                [place(-20.0, pair[0]), place(20.0, pair[0]), place(20.0, pair[1]), place(-20.0, pair[1])],
            );
        }
    }
    out
}

/// A joint known: the length of its line and how far a place stands off it.
struct Known {
    name: &'static str,
    triangles: Vec<Triangle3>,
    tool: EndMill,
    long: f64,
    off: fn(Point3) -> f64,
}

fn known() -> Vec<Known> {
    let mut pocket = Vec::new();
    parts::frame(&mut pocket, [Point3 { x: 20.0, y: 16.0, z: 0.0 }, Point3 { x: 14.0, y: 10.0, z: 0.0 }]);
    parts::frame(&mut pocket, [Point3 { x: 14.0, y: 10.0, z: 0.0 }, Point3 { x: 14.0, y: 10.0, z: -8.0 }]);
    parts::frame(&mut pocket, [Point3 { x: 14.0, y: 10.0, z: -8.0 }, Point3 { x: 0.0, y: 0.0, z: -8.0 }]);
    let groove = trough(&[Point2 { x: 0.0, y: -6.0 }, Point2 { x: 6.0, y: 0.0 }, Point2 { x: 14.0, y: 0.0 }]);
    // a fillet of 1 mm between a floor and a wall leaning 45 deg, under a ball of 2
    let fillet: Vec<Point2> = (0..=6)
        .map(|k| f64::from(k) / 6.0 * core::f64::consts::FRAC_PI_4)
        .map(|turn| Point2 { x: 4.0 + turn.sin(), y: -5.0 - turn.cos() })
        .collect();
    let last = fillet[6];
    let mut fillet: Vec<Point2> = std::iter::once(Point2 { x: 0.0, y: -6.0 }).chain(fillet).collect();
    fillet.push(Point2 { x: last.x - last.y, y: 0.0 });
    fillet.push(Point2 { x: 14.0, y: 0.0 });
    vec![
        Known {
            name: "the foot of a post",
            triangles: turned(&[
                parts::Ring { r: 18.0, z: -10.0 },
                parts::Ring { r: 8.0, z: -10.0 },
                parts::Ring { r: 8.0, z: 0.0 },
                parts::Ring { r: 0.0, z: 0.0 },
            ]),
            tool: parts::mill(parts::Nose { radius: 2.0, corner: 2.0 }),
            long: core::f64::consts::TAU * 10.0,
            off: |at| (at.x.hypot(at.y) - 10.0).hypot(at.z + 10.0),
        },
        Known {
            name: "the foot of a post under a bull nose",
            triangles: turned(&[
                parts::Ring { r: 18.0, z: -10.0 },
                parts::Ring { r: 8.0, z: -10.0 },
                parts::Ring { r: 8.0, z: 0.0 },
                parts::Ring { r: 0.0, z: 0.0 },
            ]),
            tool: parts::mill(parts::Nose { radius: 3.0, corner: 0.5 }),
            long: core::f64::consts::TAU * 11.0,
            off: |at| (at.x.hypot(at.y) - 11.0).hypot(at.z + 10.0),
        },
        Known {
            name: "the floor of a pocket",
            triangles: pocket,
            tool: parts::mill(parts::Nose { radius: 2.0, corner: 2.0 }),
            long: 2.0 * (24.0 + 16.0),
            off: |at| (12.0 - at.x.abs()).min(8.0 - at.y.abs()).abs().hypot(at.z + 8.0),
        },
        Known {
            name: "a groove",
            triangles: groove,
            tool: parts::mill(parts::Nose { radius: 2.0, corner: 2.0 }),
            long: 40.0,
            // a ball of 2 between two faces at 45 deg: its middle 2 sqrt 2 over the bottom
            off: |at| at.y.hypot(at.z + 6.0 - 2.0 * (2.0_f64.sqrt() - 1.0)),
        },
        Known {
            name: "two fillets tighter than the cutter",
            triangles: trough(&fillet),
            tool: parts::mill(parts::Nose { radius: 2.0, corner: 2.0 }),
            long: 80.0,
            // touching the floor and the wall at once: 2 tan(22.5 deg) short of where they would meet, at 4 + tan(22.5
            // deg)
            off: |at| (at.y.abs() - (4.0 + 22.5_f64.to_radians().tan() * (1.0 - 2.0))).hypot(at.z + 6.0),
        },
    ]
}

#[test]
fn every_joint_is_one_line_as_long_as_it_is_on_it_and_into_no_part() {
    for Known { name, triangles, tool, long, off } in known() {
        let surface = Surface::of(&triangles).expect("a part");
        let job = job(&surface, tool);
        let path = job.toolpath(&|| false).unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
        let lines = lines(&path);
        let whole: f64 = lines.iter().map(|line| length(line)).sum();
        let count = if name.starts_with("two") { 2 } else { 1 };
        let parts::Off { by: deep, at: place } = parts::deepest(&path, tool, &triangles).expect("a path");
        let most = kit::tips(&path, &[MoveKind::Cut], 0.1).into_iter().map(off).fold(0.0, f64::max);
        assert_eq!(lines.len(), count, "{name}: {:?}", lines.iter().map(|line| length(line)).collect::<Vec<_>>());
        assert!((whole - long).abs() < 0.02 * long, "{name}: {whole} long and not {long}");
        assert!(most < 0.05, "{name}: {most} off the joint");
        assert!(deep <= NEAR, "{name}: cut {deep} deep at {place:?}");
        assert_eq!(path, job.toolpath(&|| false).expect("again"), "{name}: two paths of one job");
    }
}

#[test]
fn a_fillet_the_cutter_gets_into_is_no_joint_and_is_refused_by_words() {
    let round: Vec<parts::Ring> = std::iter::once(parts::Ring { r: 20.0, z: -8.0 })
        .chain((0..=9).map(|k| f64::from(k) / 9.0 * core::f64::consts::FRAC_PI_2).map(|t| {
            // a fillet of 3 mm in facets of 10 deg
            parts::Ring { r: 11.0 - 3.0 * t.sin(), z: -5.0 - 3.0 * t.cos() }
        }))
        .chain([parts::Ring { r: 8.0, z: 0.0 }, parts::Ring { r: 0.0, z: 0.0 }])
        .collect();
    let triangles = turned(&round);
    let surface = Surface::of(&triangles).expect("a part");
    let refused = job(&surface, parts::mill(parts::Nose { radius: 2.0, corner: 2.0 })).toolpath(&|| false);
    assert!(matches!(refused, Err(PencilRefusal::NoJoint { .. })), "{refused:?}");
    // a post ten high, the cutter feeding from 1 over its middle
    let high = Surface::of(&turned(&[
        parts::Ring { r: 18.0, z: -2.0 },
        parts::Ring { r: 8.0, z: -2.0 },
        parts::Ring { r: 8.0, z: 8.0 },
        parts::Ring { r: 0.0, z: 8.0 },
    ]))
    .expect("a post");
    let low = job(&high, parts::mill(parts::Nose { radius: 2.0, corner: 2.0 })).toolpath(&|| false);
    assert!(matches!(low, Err(PencilRefusal::PartOverRetract { .. })), "{low:?}");
    // a cutter wider than the fillet has it
    job(&surface, parts::mill(parts::Nose { radius: 4.0, corner: 4.0 }))
        .toolpath(&|| false)
        .expect("a joint of the wider cutter");
}

#[test]
fn passes_beside_a_joint_stand_as_far_off_it_over_the_part_as_asked() {
    let [_, _, pocket, groove, _] = <[Known; 5]>::try_from(known()).unwrap_or_else(|_| panic!("five parts"));
    let sides =
        SidePasses { count: NonZeroU32::new(2).expect("two"), apart: Stepover::new(Length::mm(0.5)).expect("apart") };
    // in a groove every pass lies on a face of 45 deg
    let surface = Surface::of(&groove.triangles).expect("a part");
    let path = PencilJob { beside: Some(sides), ..job(&surface, groove.tool) }.toolpath(&|| false).expect("a path");
    let lines = lines(&path);
    let far: Vec<f64> = lines.iter().map(|line| line[line.len() / 2].y).collect();
    let leg = 0.5_f64.sqrt();
    let mut asked = [1.0, 1.0, 0.5, 0.5, 0.0].iter().map(|far| far * leg);
    assert_eq!(lines.len(), 5, "{far:?}");
    assert!(far.iter().all(|far| (far.abs() - asked.next().unwrap_or(9.0)).abs() < 0.03), "{far:?}");
    for part in [pocket, groove] {
        let surface = Surface::of(&part.triangles).expect("a part");
        let path = PencilJob { beside: Some(sides), ..job(&surface, part.tool) }.toolpath(&|| false).expect("a path");
        let parts::Off { by: deep, at: place } = parts::deepest(&path, part.tool, &part.triangles).expect("a path");
        assert!(deep <= NEAR, "{}: cut {deep} deep at {place:?}", part.name);
    }
}

#[test]
fn a_square_corner_is_found_when_none_wider_is_asked_and_its_floor_rises_by_a_rounding() {
    for rises in [0.0, 1e-13, -1e-13] {
        let half = [(0.0, -5.0 - rises), (8.0, -5.0), (8.0, 0.0), (14.0, 0.0)].map(|(x, y)| Point2 { x, y });
        let surface = Surface::of(&trough(&half)).expect("a part");
        let joint = JointAngle::of_corner(Angle::degrees(90.0)).expect("a corner");
        let path = PencilJob { joint, ..job(&surface, parts::mill(parts::Nose { radius: 2.0, corner: 2.0 })) }
            .toolpath(&|| false);
        assert_eq!(lines(&path.expect("a path")).len(), 2, "the floor rising {rises} mm to its walls");
    }
}

#[test]
fn a_tapered_ball_runs_along_a_groove_as_its_ball_alone_does() {
    let [_, _, _, groove, _] = <[Known; 5]>::try_from(known()).unwrap_or_else(|_| panic!("five parts"));
    let surface = Surface::of(&groove.triangles).expect("a part");
    let sides =
        SidePasses { count: NonZeroU32::new(2).expect("two"), apart: Stepover::new(Length::mm(0.2)).expect("apart") };
    let rows = |cutter: CutterSwept| {
        let over = Dropped::new(&surface, cutter, Leave::NONE).expect("a cutter");
        let job = PencilJob { over, beside: Some(sides), ..job(&surface, groove.tool) };
        lines(&job.toolpath(&|| false).expect("a path"))
    };
    // a ball of 2 mm under a shank three times as wide, its cone steeper than the sides of the groove
    let shape = CutterShape::TaperedBall(TaperedBallSize {
        ball: Length::mm(2.0),
        diameter: Length::mm(6.0),
        taper: Angle::degrees(5.0),
        flutes: 2,
        flute_length: Length::mm(20.0),
    });
    let (ball, tapered) =
        (rows(parts::form(parts::mill(parts::Nose { radius: 1.0, corner: 1.0 }))), rows(shape.swept()));
    assert_eq!((ball.len(), tapered.len()), (5, 5));
    for (one, other) in ball.iter().zip(&tapered) {
        let (one, other) = (one[one.len() / 2], other[other.len() / 2]);
        assert!((one.y - other.y).hypot(one.z - other.z) < NEAR, "{one:?} by the ball, {other:?} tapered");
    }
}

#[test]
fn no_pass_beside_a_joint_goes_under_the_bottom() {
    // a floor falling away from the foot of a wall at 8: the farther a pass from the wall, the lower
    let place = |x: f64, y: f64| Point2 { x, y };
    let falls = [place(0.0, -9.0), place(8.0, -5.0), place(8.0, 0.0), place(14.0, 0.0)];
    // and along the wall, so a pass begins over the bottom and ends under it
    let leaning = |one: Triangle3| Triangle3 { corners: one.corners.map(|at| Point3 { z: at.z + 0.05 * at.x, ..at }) };
    let leaning: Vec<Triangle3> = trough(&falls).into_iter().map(leaning).collect();
    let surface = Surface::of(&leaning).expect("a part");
    let sides =
        SidePasses { count: NonZeroU32::new(3).expect("three"), apart: Stepover::new(Length::mm(0.5)).expect("apart") };
    let bottom = -6.0;
    let heights = |bottom| Heights::new(HeightsSpec { clearance: 15.0, retract: 5.0, top: 1.0, bottom });
    let lowest = |bottom: f64| {
        let heights = heights(bottom).expect("heights");
        let job = PencilJob {
            beside: Some(sides),
            heights,
            ..job(&surface, parts::mill(parts::Nose { radius: 2.0, corner: 2.0 }))
        };
        let path = job.toolpath(&|| false).expect("a path");
        kit::tips(&path, &[MoveKind::Cut], 0.1).into_iter().map(|at| at.z).fold(f64::INFINITY, f64::min)
    };
    assert!(lowest(-20.0) < bottom - 0.1, "the passes of the wall run lower than the bottom asked next");
    assert!(lowest(bottom) >= bottom - tol::SAME_POINT.mm, "cut down to {}", lowest(bottom));
}

#[test]
fn no_part_is_cut_into_whatever_its_joints_and_the_corners_of_a_drafted_pocket_are_lines_of_their_own() {
    let sides =
        SidePasses { count: NonZeroU32::new(2).expect("two"), apart: Stepover::new(Length::mm(0.4)).expect("apart") };
    for part in parts::parts() {
        let surface = Surface::of(&part.triangles).expect("a part");
        for tool in [
            parts::mill(parts::Nose { radius: 2.0, corner: 2.0 }),
            parts::mill(parts::Nose { radius: 3.0, corner: 1.0 }),
            parts::mill(parts::Nose { radius: 2.0, corner: 0.0 }),
        ] {
            let path = match (PencilJob { beside: Some(sides), ..job(&surface, tool) }).toolpath(&|| false) {
                Ok(path) => path,
                // facets of 10 deg are no joints, however steep they stand
                Err(PencilRefusal::NoJoint { .. }) if part.name == "bowl" => continue,
                Err(refused) => panic!("{}: {refused:?}", part.name),
            };
            let alone = lines(&job(&surface, tool).toolpath(&|| false).expect("the joints")).len();
            let parts::Off { by: deep, at: place } = parts::deepest(&path, tool, &part.triangles).expect("a path");
            assert!(deep <= NEAR, "{}: cut {deep} deep at {place:?}", part.name);
            let joints = match part.name {
                // the floor and four corners
                "drafted pocket" => 5,
                "ring" | "terrace" => 2,
                _ => 1,
            };
            assert_eq!(alone, joints, "{} under a corner of {}", part.name, tool.corner().mm);
        }
    }
}

#[test]
fn no_way_from_a_groove_to_the_next_goes_through_the_ridge_between_them() {
    let ys = [-14.0, -5.0, -2.5, 0.0, 2.5, 5.0, 14.0];
    let zs = [0.0, 0.0, -2.5, 0.0, -2.5, 0.0, 0.0];
    let mut triangles = Vec::new();
    for place in 0..6 {
        let corner = |x: f64, one: usize| Point3 { x, y: ys[one], z: zs[one] };
        parts::quad(
            &mut triangles,
            [corner(-10.0, place), corner(10.0, place), corner(10.0, place + 1), corner(-10.0, place + 1)],
        );
    }
    let surface = Surface::of(&triangles).expect("a part");
    let tool = parts::mill(parts::Nose { radius: 1.0, corner: 1.0 });
    let path = PencilJob { low_within: Length::mm(30.0), ..job(&surface, tool) }.toolpath(&|| false).expect("a path");
    assert_eq!(lines(&path).len(), 2);
    let parts::Off { by: deep, at: place } = parts::deepest(&path, tool, &triangles).expect("a path");
    assert!(deep <= NEAR, "cut {deep} deep at {place:?}");
}

#[test]
fn the_wall_of_a_joint_stands_on_the_side_the_direction_asks() {
    let [post, ..] = <[Known; 5]>::try_from(known()).unwrap_or_else(|_| panic!("five parts"));
    let surface = Surface::of(&post.triangles).expect("a part");
    let round = |direction| {
        let path = PencilJob { direction, ..job(&surface, post.tool) }.toolpath(&|| false).expect("a path");
        let line = lines(&path).concat();
        line.windows(2).map(|pair| pair[0].x * pair[1].y - pair[0].y * pair[1].x).sum::<f64>()
    };
    // the post on the right of the way: clockwise about it
    assert!(round(Direction::Climb) < 0.0 && round(Direction::Conventional) > 0.0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn a_groove_whose_mesh_shakes_is_one_line_from_end_to_end(
        lean in 20.0_f64..70.0, turn in 0.0_f64..3.0, radius in 1.0_f64..3.0,
        shakes in proptest::collection::vec(-0.01_f64..0.01, 41 * 5),
    ) {
        // five rows of places 1 mm apart along the groove, the middle one its bottom
        let up = 5.0 * lean.to_radians().tan();
        let rows = [-10.0, -5.0, 0.0, 5.0, 10.0];
        let heights = [up, 0.0, -up, 0.0, up].map(|z| z - up);
        let place = |column: usize, row: usize| {
            let (x, y) = (qymcad_value::real(column) - 20.0, rows[row]);
            let z = heights[row] + shakes[column * 5 + row];
            Point3 { x: x * turn.cos() - y * turn.sin(), y: x * turn.sin() + y * turn.cos(), z }
        };
        let mut triangles = Vec::new();
        for column in 0..40 {
            for row in 0..4 {
                parts::quad(&mut triangles, [place(column, row), place(column + 1, row), place(column + 1, row + 1), place(column, row + 1)]);
            }
        }
        let surface = Surface::of(&triangles).expect("a part");
        let tool = parts::mill(parts::Nose { radius, corner: radius });
        let mut job = job(&surface, tool);
        // asked at the very angle the mesh shakes about, the line goes on where it is a hair under
        job.joint = JointAngle::of_corner(Angle::degrees(180.0 - (2.0 * lean - 0.05).min(90.0))).expect("an angle");
        job.heights = Heights::new(HeightsSpec { clearance: 15.0, retract: 5.0, top: 0.5, bottom: -40.0 }).expect("heights");
        let path = job.toolpath(&|| false).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
        let lines = lines(&path);
        let longs: Vec<f64> = lines.iter().map(|line| length(line)).collect();
        prop_assert!(longs.len() == 1 && longs[0] > 38.0 && longs[0] < 40.5, "{:?}", longs);
        let parts::Off { by: deep, .. } = parts::deepest(&path, tool, &triangles).expect("a path");
        prop_assert!(deep <= NEAR, "cut {} deep", deep);
    }
}

#[test]
fn a_pencil_is_the_same_on_any_number_of_threads() {
    for Known { triangles, tool, .. } in known() {
        kit::same_on_threads(&triangles, kit::Tries::Alike, |surface, stopped| job(surface, tool).toolpath(stopped));
    }
}
