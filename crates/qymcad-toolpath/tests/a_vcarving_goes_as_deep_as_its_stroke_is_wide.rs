//! A V-CARVING GOES AS DEEP AS ITS STROKE IS WIDE: over a table of cones (60, 90 and 120 deg, sharp and with a flat
//! point) and of regions (straight strokes of several widths, a ring with its island, a rectangle with rounded
//! corners), every place the point of the cone cuts stands at the centre of the widest circle the region holds there,
//! as deep as the cone is that wide, no deeper than the bottom asked; between two places the cone crosses no wall; the
//! middle of a straight stroke is cut at the depth its width gives; a sharp corner rises to the top at its point; a
//! floor wider than the cone is cleared at the bottom with ridges no higher than 0.1 mm.

use qymcad_curve2::Contour;
use qymcad_curve2::arrange::Region;
use qymcad_math::{Length, Point2, Point3, Vec2};
use qymcad_toolpath::{CarveRefusal, ConeSize, DrawnRun, Heights, HeightsSpec, RunKind, StepDown, Toolpath, VCarveJob};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// How far a place may stand from the centre of its widest circle, read as the radius of the cone at the top, mm: the
/// sag the walls are laid with, the reach a circle is taken as touching by, and the halving it is found by.
const PLACE: f64 = 0.015;
/// How much a straight move between two places may cut past a wall, read the same way, mm.
const BETWEEN: f64 = 0.03;
/// How near the point of a square corner the cone rises, mm: a circle is taken as touching a wall within 0.005 mm, so
/// the one at a corner of 90 deg is 0.017 mm wide, its centre 0.012 mm off the point and the cone 0.03 mm deep at 60
/// deg.
const CORNER: f64 = 0.02;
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

fn regions() -> Vec<Carved> {
    let ring = Region { outer: kit::square(20.0), holes: vec![kit::square(17.0)] };
    let rounded = Region { outer: kit::rounded_rectangle(Vec2 { x: 14.0, y: 3.0 }, 1.0), holes: Vec::new() };
    vec![
        Carved { name: "a stroke 0.6 wide", region: stroke(0.6) },
        Carved { name: "a stroke 1.2 wide", region: stroke(1.2) },
        Carved { name: "a stroke 2.4 wide", region: stroke(2.4) },
        Carved { name: "a ring 1.5 wide", region: ring },
        Carved { name: "a rectangle 14 x 3, its corners rounded by 1", region: rounded },
    ]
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
        let risen = points.iter().any(|p| flat(*p).distance(corner) < CORNER && p.z > -CORNER * kit::rise(sharp));
        assert!(risen, "the corner {corner:?} is not cut up to its point");
    }
}

#[test]
fn a_floor_wider_than_the_cone_is_cleared_at_the_bottom_with_low_ridges() {
    for cone in [kit::cone(60.0), kit::cone(90.0), ConeSize { tip: Length::mm(0.4), ..kit::cone(90.0) }] {
        let depth = 1.0;
        let region = Region { outer: kit::square(12.0), holes: Vec::new() };
        let path = carved_or_fail(&region, cone, depth, "a square 12");
        let floor: Vec<Piece> = cuts(&path)
            .into_iter()
            .flat_map(|run| pieces(&run.points))
            .filter(|piece| (piece.from.z + depth).abs() < 1e-6 && (piece.to.z + depth).abs() < 1e-6)
            .collect();
        let widest = reach(cone, -depth);
        for i in 0..=48 {
            for j in 0..=48 {
                let q = Point2 { x: -6.0 + 0.25 * f64::from(i), y: -6.0 + 0.25 * f64::from(j) };
                if region.distance_to(q).is_none_or(|wall| wall < widest + 0.05) {
                    continue;
                }
                let near = floor.iter().map(|piece| off_segment(q, *piece)).fold(f64::INFINITY, f64::min);
                let ridge = (near - cone.tip.mm / 2.0).max(0.0) * kit::rise(cone);
                assert!(ridge <= RIDGE, "a ridge {ridge} high is left at {q:?} by the cone {cone:?}");
            }
        }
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
