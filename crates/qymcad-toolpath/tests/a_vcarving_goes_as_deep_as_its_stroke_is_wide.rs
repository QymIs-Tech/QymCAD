//! A V-CARVING GOES AS DEEP AS ITS STROKE IS WIDE: over a table of cones (60, 90 and 120 deg, sharp and with a flat
//! point) and of regions (straight strokes of several widths, a ring with its island, a rectangle with rounded
//! corners), every place the point of the cone cuts stands at the centre of the widest circle the region holds there,
//! as deep as the cone is that wide, no deeper than the bottom asked; between two places the cone crosses no wall; the
//! middle of a straight stroke is cut at the depth its width gives; a sharp corner rises to the top at its point; a
//! floor wider than the cone is cleared at the bottom with ridges no higher than 0.1 mm, a loop of its own only round a
//! room its centre line cannot reach all of - the junction of a Y, the corners of a ring with sharp corners and round
//! dots among the floors; the cutter goes down once for every wall, the passes over a floor joined across it; a floor
//! 120 mm across is cleared, not refused.

use qymcad_curve2::Contour;
use qymcad_curve2::arrange::Region;
use qymcad_math::{Box2, Length, Point2, Point3, Vec2};
use qymcad_toolpath::{CarveRefusal, ConeSize, DrawnRun, Heights, HeightsSpec, RunKind, StepDown, Toolpath, VCarveJob};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// How far a place may stand from the centre of its widest circle, read as the radius of the cone at the top, mm: the
/// sag the walls are laid with, the reach a circle is taken as touching by, and the halving it is found by.
const PLACE: f64 = 0.015;
/// How much a straight move between two places may cut past a wall, read the same way, mm.
const BETWEEN: f64 = 0.03;
/// How near the point of a sharp corner the cone rises, mm: it passes the point itself, at the top.
const CORNER: f64 = 0.001;
/// The highest ridge left on a floor wider than the cone, mm, with the reach of the samples it is read at.
const RIDGE: f64 = 0.1 + 0.01;

/// A region carved, by name.
struct Carved {
    name: &'static str,
    region: Region<usize>,
}

/// A cone, by name.
struct Cone {
    name: &'static str,
    size: ConeSize,
}

fn cones() -> Vec<Cone> {
    vec![
        Cone { name: "60 deg sharp", size: kit::cone(60.0) },
        Cone { name: "90 deg sharp", size: kit::cone(90.0) },
        Cone { name: "120 deg sharp", size: kit::cone(120.0) },
        Cone { name: "60 deg, a flat of 0.2", size: ConeSize { tip: Length::mm(0.2), ..kit::cone(60.0) } },
    ]
}

/// The rectangle `size` about the origin, counter-clockwise.
fn rectangle(size: Vec2) -> Contour<usize> {
    let w = 0.5 * size.x;
    let h = 0.5 * size.y;
    kit::polygon(&[Point2 { x: -w, y: -h }, Point2 { x: w, y: -h }, Point2 { x: w, y: h }, Point2 { x: -w, y: h }])
}

/// A straight stroke 30 long and `width` wide.
fn stroke(width: f64) -> Region<usize> {
    Region { outer: rectangle(Vec2 { x: 30.0, y: width }), holes: Vec::new() }
}

/// A Y of three strokes `width` wide and 3 long from where they meet, 120 deg apart.
fn y_of(width: f64) -> Region<usize> {
    let half = width / 2.0;
    let way = |degrees: f64| Vec2 { x: degrees.to_radians().cos(), y: degrees.to_radians().sin() };
    let origin = Point2 { x: 0.0, y: 0.0 };
    let mut corners = Vec::new();
    for arm in [270.0, 30.0, 150.0] {
        let along = way(arm);
        let left = way(arm + 90.0);
        // the inner corner between two strokes stands on the line halfway between them, off their middle lines by
        // the half width
        corners.push(origin + way(arm - 60.0) * (half / 60.0_f64.to_radians().sin()));
        corners.push(origin + along * 3.0 - left * half);
        corners.push(origin + along * 3.0 + left * half);
    }
    Region { outer: kit::polygon(&corners), holes: Vec::new() }
}

fn regions() -> Vec<Carved> {
    let ring = Region { outer: kit::square(20.0), holes: vec![kit::square(17.0)] };
    let rounded = Region { outer: kit::rounded_rectangle(Vec2 { x: 14.0, y: 3.0 }, 1.0), holes: Vec::new() };
    let sharp_ring = Region { outer: kit::square(8.0), holes: vec![kit::square(8.0 - 2.0 * 1.3)] };
    vec![
        Carved { name: "a stroke 0.6 wide", region: stroke(0.6) },
        Carved { name: "a stroke 1.2 wide", region: stroke(1.2) },
        Carved { name: "a stroke 2.4 wide", region: stroke(2.4) },
        Carved { name: "a ring 1.5 wide", region: ring },
        Carved { name: "a rectangle 14 x 3, its corners rounded by 1", region: rounded },
        Carved { name: "a Y of strokes 1.4 wide", region: y_of(1.4) },
        Carved { name: "a ring 1.3 wide with sharp corners", region: sharp_ring },
        Carved { name: "a dot 1.5 across", region: dot(1.5) },
        Carved { name: "a dot 1.8 across", region: dot(1.8) },
        Carved { name: "a dot 2.06 across", region: dot(2.06) },
        Carved { name: "a dot 2.6 across", region: dot(2.6) },
    ]
}

/// A round dot `across` wide: the dot of an "i", a full stop.
fn dot(across: f64) -> Region<usize> {
    Region { outer: kit::circle(Point2 { x: 0.0, y: 0.0 }, across / 2.0), holes: Vec::new() }
}

/// The cone of a letter carved 1 mm deep: 40 deg, a flat of 0.2, its strokes of 1.2 to 1.5 wider than it at the
/// bottom.
fn letter_cone() -> ConeSize {
    ConeSize { tip: Length::mm(0.2), ..kit::cone(40.0) }
}

/// The heights of a carving from the top at 0 down to `depth`.
fn heights(depth: f64) -> Heights {
    Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -depth }).expect("heights in order")
}

/// The carving of `regions` by `cone` down to `depth`, in one pass.
fn carved(regions: &[Region<usize>], cone: ConeSize, depth: f64) -> Result<Toolpath, CarveRefusal> {
    let step_down = StepDown::new(Length::mm(depth)).expect("a step down");
    VCarveJob { regions, cone, heights: heights(depth), step_down, feeds: kit::feeds() }.toolpath()
}

/// How wide the cone is at the top when its point is at `z`, the top at 0: the radius of the circle it cuts there.
fn reach(cone: ConeSize, z: f64) -> f64 {
    cone.tip.mm / 2.0 + (-z).max(0.0) / kit::rise(cone)
}

fn flat(p: Point3) -> Point2 {
    Point2 { x: p.x, y: p.y }
}

/// The runs of the path that cut.
fn cuts(path: &Toolpath) -> Vec<DrawnRun> {
    path.drawn(Length::mm(0.001)).into_iter().filter(|run| run.kind == RunKind::Cut).collect()
}

/// A loop of a walk being run, and the place of the loop before it the walk goes back to after it; `None` for the one
/// gone down into.
struct Running {
    hook: Option<Point2>,
    ring: Vec<Point3>,
}

/// THE LOOPS OF `path`, taken apart where the walk goes off across the floor from one to the next and comes back: every
/// one as its places in the order run.
fn loops_run(path: &Toolpath) -> Vec<Vec<Point3>> {
    let mut done = Vec::new();
    let mut open: Vec<Running> = Vec::new();
    for run in path.drawn(Length::mm(0.001)) {
        match run.kind {
            RunKind::Cut => {
                if let Some(top) = open.last_mut() {
                    top.ring.extend(run.points);
                }
            }
            RunKind::Lead => {
                for Piece { from, to } in pieces(&run.points) {
                    let hook = open.last().and_then(|top| top.hook);
                    if hook.is_some_and(|hook| hook.distance(flat(to)) < 1e-6) {
                        done.extend(open.pop().map(|top| top.ring));
                    } else {
                        open.push(Running { hook: Some(flat(from)), ring: vec![to] });
                    }
                }
            }
            RunKind::Plunge => {
                done.extend(open.drain(..).map(|top| top.ring));
                open.push(Running { hook: None, ring: run.points.last().copied().into_iter().collect() });
            }
            RunKind::Rapid => {}
        }
    }
    done.extend(open.into_iter().map(|top| top.ring));
    done
}

/// THE PLACES AND THE MOVES BETWEEN THEM, against the region: each place the centre of the widest circle the region
/// holds there, no wider than the cone at the bottom, and as deep as the cone is that wide; each move between two
/// places off every wall by the width of the cone over it.
fn carved_as_it_should(carved: &Carved, cone: &Cone, depth: f64) {
    let what = format!("{} by the cone {}", carved.name, cone.name);
    let region = &carved.region;
    let path = carved_or_fail(region, cone.size, depth, &what);
    let widest = reach(cone.size, -depth);
    let tip = cone.size.tip.mm / 2.0;
    let runs = cuts(&path);
    assert!(!runs.is_empty(), "{what}: nothing cut");
    for run in &runs {
        for p in &run.points {
            assert!(p.z >= -depth - 1e-9, "{what}: {p:?} below the bottom");
            let wall = region.distance_to(flat(*p)).expect("a region with walls");
            assert!(region.contains(flat(*p)) || wall < PLACE, "{what}: {p:?} out of the region");
            let held = wall.min(widest).max(tip);
            assert!((reach(cone.size, p.z) - held).abs() < PLACE, "{what}: {p:?} reaches past the circle of {held}");
        }
        for Piece { from, to } in pieces(&run.points) {
            for k in 1..8 {
                let share = f64::from(k) / 8.0;
                let p = Point3 { x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share, z: from.z };
                let z = from.z + (to.z - from.z) * share;
                let wall = region.distance_to(flat(p)).expect("a region with walls");
                if z < 0.0 {
                    assert!(reach(cone.size, z) <= wall.max(tip) + BETWEEN, "{what}: the cone crosses a wall at {p:?}");
                }
            }
        }
    }
}

fn carved_or_fail(region: &Region<usize>, cone: ConeSize, depth: f64, what: &str) -> Toolpath {
    match carved(core::slice::from_ref(region), cone, depth) {
        Ok(path) => path,
        Err(refusal) => panic!("{what}: refused {refusal:?}"),
    }
}

/// The whole height of the flanks of `cone`, a hair under it.
fn deepest(cone: ConeSize) -> f64 {
    cone.flank().mm * 0.999
}

#[test]
fn every_place_is_the_centre_of_the_widest_circle_there_and_no_move_crosses_a_wall() {
    for cone in cones() {
        for carved in regions() {
            carved_as_it_should(&carved, &cone, deepest(cone.size));
        }
    }
}

#[test]
fn the_middle_of_a_straight_stroke_is_cut_as_deep_as_its_width_gives() {
    for cone in cones() {
        for width in [0.6, 1.2, 2.4] {
            let path = carved_or_fail(&stroke(width), cone.size, deepest(cone.size), cone.name);
            let wanted = -(width / 2.0 - cone.size.tip.mm / 2.0) * kit::rise(cone.size);
            let middle: Vec<Point3> = cuts(&path)
                .into_iter()
                .flat_map(|run| run.points)
                .filter(|p| p.x.abs() < 15.0 - width && p.z < 0.0)
                .collect();
            assert!(!middle.is_empty(), "{}, {width} wide: the middle not cut", cone.name);
            for p in middle {
                assert!(p.y.abs() < PLACE, "{}, {width} wide: {p:?} off the middle line", cone.name);
                assert!(
                    (p.z - wanted).abs() < PLACE * kit::rise(cone.size),
                    "{}, {width} wide: {p:?} not at {wanted}",
                    cone.name
                );
            }
        }
    }
}

#[test]
fn a_sharp_corner_of_a_stroke_rises_to_the_top_at_its_point() {
    let sharp = kit::cone(60.0);
    let path = carved_or_fail(&stroke(2.0), sharp, deepest(sharp), "a stroke 2 wide");
    let points: Vec<Point3> = cuts(&path).into_iter().flat_map(|run| run.points).collect();
    for corner in [Point2 { x: -15.0, y: -1.0 }, Point2 { x: 15.0, y: -1.0 }, Point2 { x: 15.0, y: 1.0 }] {
        let risen = points.iter().any(|p| flat(*p).distance(corner) < CORNER && p.z > -CORNER);
        assert!(risen, "the corner {corner:?} is not cut up to its point");
    }
}

#[test]
fn a_floor_wider_than_the_cone_is_cleared_at_the_bottom_with_low_ridges() {
    let square = Region { outer: kit::square(12.0), holes: Vec::new() };
    for cone in [kit::cone(60.0), kit::cone(90.0), ConeSize { tip: Length::mm(0.4), ..kit::cone(90.0) }] {
        no_high_ridge(&square, cone, "a square 12");
    }
    for carved in regions() {
        no_high_ridge(&carved.region, letter_cone(), carved.name);
    }
}

#[test]
fn every_loop_at_the_bottom_of_a_floor_rings_a_room_wider_than_two_reaches_less_a_ring() {
    let cone = letter_cone();
    let depth = 1.0;
    // the reach the cone leaves a ridge of 0.1 at, the rings three quarters of it apart: a loop of its own only round a
    // piece the centre line cannot reach all of
    let reach = cone.tip.mm / 2.0 + 0.1 / kit::rise(cone);
    let room = 2.0 * reach - 0.75 * reach - LAID;
    for carved in regions() {
        let path = carved_or_fail(&carved.region, cone, depth, carved.name);
        for run in loops_run(&path) {
            let mut ring: Vec<Point2> = run.iter().map(|p| flat(*p)).collect();
            if run.iter().any(|p| (p.z + depth).abs() >= 1e-6) {
                continue;
            }
            // the fan round a corner stands on one place, and the last point closes the loop on the first: sides of no
            // length
            ring.dedup_by(|a, b| a.distance(*b) < 1e-6);
            if ring.len() == 1 {
                // a dot: the point of the cone stands at the middle of its piece, no loop
                continue;
            }
            let closing = ring.pop();
            let closed = closing.is_some_and(|last| ring.first().is_some_and(|first| first.distance(last) < 1e-6));
            assert!(closed, "{}: a loop at the bottom ends at {closing:?}, not where it began", carved.name);
            if qymcad_math::ring_area(&ring) < 0.0 {
                ring.reverse();
            }
            let inside = Region { outer: kit::polygon(&ring), holes: Vec::new() };
            // a room the loop shrunk by `room` keeps holds the circle; the shrinking of a loop of many short sides may
            // give nothing where something is left, so a room it gives none is read on a grid
            let holds = !inside.shrunk(Length::mm(room)).expect("the loop shrunk").is_empty();
            let held = if holds { room } else { widest_held(&inside) };
            assert!(
                held < WALKED || held >= room,
                "{}: a loop at the bottom round a room {held} wide, under {room}",
                carved.name
            );
        }
    }
}

#[test]
fn the_cutter_goes_down_once_for_every_wall_and_passes_over_the_floor_between_its_passes() {
    let cone = letter_cone();
    let depth = 1.0;
    let widest = reach(cone, -depth);
    for carved in regions() {
        let path = carved_or_fail(&carved.region, cone, depth, carved.name);
        let runs = path.drawn(Length::mm(0.001));
        let down = runs.iter().filter(|run| run.kind == RunKind::Plunge).count();
        assert_eq!(down, 1 + carved.region.holes.len(), "{}: the cutter goes down {down} times", carved.name);
        for p in runs.iter().filter(|run| run.kind == RunKind::Lead).flat_map(|run| &run.points) {
            assert!((p.z + depth).abs() < 1e-9, "{}: across the floor at {p:?}, not on it", carved.name);
            let wall = carved.region.distance_to(flat(*p)).expect("a region with walls");
            assert!(wall > widest - PLACE, "{}: across a wall at {p:?}, {wall} off it", carved.name);
        }
    }
}

#[test]
fn a_floor_120_mm_across_is_cleared_and_not_refused() {
    let square = Region { outer: kit::square(120.0), holes: Vec::new() };
    let path = carved_or_fail(&square, kit::cone(60.0), 1.0, "a square 120");
    let middle = Point2 { x: 0.0, y: 0.0 };
    // the rings of a sharp cone of 60 deg stand 0.043 mm apart
    let near = path.legs().map(|leg| flat(leg.step.to()).distance(middle)).fold(f64::INFINITY, f64::min);
    assert!(near < 0.1, "the middle of the floor is not reached: {near} off");
}

/// The widest room a walk out along a centre line and back reads as, mm: a circle is taken as touching a wall within
/// 0.005 mm, so the centres from the two walls of a stroke stand up to 0.01 apart, read on a grid of 0.005; three times
/// that.
const WALKED: f64 = 0.03;
/// How much narrower a room reads through its loop laid as lines and on a grid, mm: the sag the walls are laid with and
/// the grid.
const LAID: f64 = 0.01;

/// The radius of the widest circle `inside` holds, read on a grid of 0.005 mm.
fn widest_held(inside: &Region<usize>) -> f64 {
    let Box2::Spanned(bounds) = inside.outer.bounds() else { return 0.0 };
    let grid = 0.005;
    let mut widest: f64 = 0.0;
    let mut x = bounds.min.x;
    while x <= bounds.max.x {
        let mut y = bounds.min.y;
        while y <= bounds.max.y {
            let q = Point2 { x, y };
            if inside.contains(q) {
                widest = widest.max(inside.distance_to(q).unwrap_or(0.0));
            }
            y += grid;
        }
        x += grid;
    }
    widest
}

/// No place of the floor of `region` carved 1 mm deep by `cone` - farther from its walls than the cone at the bottom
/// is wide - is left under a ridge higher than [`RIDGE`] by the cuts at the bottom.
fn no_high_ridge(region: &Region<usize>, cone: ConeSize, name: &str) {
    let depth = 1.0;
    let path = carved_or_fail(region, cone, depth, name);
    let floor: Vec<Piece> = path
        .drawn(Length::mm(0.001))
        .into_iter()
        .filter(|run| matches!(run.kind, RunKind::Cut | RunKind::Lead))
        .flat_map(|run| pieces(&run.points))
        .filter(|piece| (piece.from.z + depth).abs() < 1e-6 && (piece.to.z + depth).abs() < 1e-6)
        .collect();
    let widest = reach(cone, -depth);
    let Box2::Spanned(bounds) = region.outer.bounds() else { panic!("{name}: an outline of no size") };
    let grid = 0.05;
    let columns = ((bounds.max.x - bounds.min.x) / grid).ceil();
    let rows = ((bounds.max.y - bounds.min.y) / grid).ceil();
    let mut i = 0.0;
    while i <= columns {
        let mut j = 0.0;
        while j <= rows {
            let q = Point2 { x: bounds.min.x + grid * i, y: bounds.min.y + grid * j };
            j += 1.0;
            if region.distance_to(q).is_none_or(|wall| wall < widest + 0.05) || !region.contains(q) {
                continue;
            }
            let near = floor.iter().map(|piece| off_segment(q, *piece)).fold(f64::INFINITY, f64::min);
            let ridge = (near - cone.tip.mm / 2.0).max(0.0) * kit::rise(cone);
            assert!(ridge <= RIDGE, "{name}: a ridge {ridge} high is left at {q:?} by the cone {cone:?}");
        }
        i += 1.0;
    }
}

/// A straight piece of a run.
#[derive(Clone, Copy, Debug)]
struct Piece {
    from: Point3,
    to: Point3,
}

/// The straight pieces of a run through `points`.
fn pieces(points: &[Point3]) -> Vec<Piece> {
    points
        .windows(2)
        .filter_map(|pair| if let [from, to] = pair { Some(Piece { from: *from, to: *to }) } else { None })
        .collect()
}

/// How far `q` stands from `piece` seen from above.
fn off_segment(q: Point2, piece: Piece) -> f64 {
    let from = flat(piece.from);
    let to = flat(piece.to);
    let along = to - from;
    let length = along.dot(along);
    let share = if length > 0.0 { ((q - from).dot(along) / length).clamp(0.0, 1.0) } else { 0.0 };
    q.distance(from + along * share)
}
