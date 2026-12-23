//! The one triangulation: polygons with and without holes come back as triangles covering them once, each corner
//! traced to the point it came from; a polygon that has no triangulation comes back as a typed refusal.

use qymcad_math::{Point2, Point3, ring_area, ring_holds};
use qymcad_mesh::{Ring, Triangle2, TriangulateRefusal, flatten, triangulate};
use qymcad_phrase::{MessageKey, Said, Tone};

#[path = "common/regular.rs"]
mod regular;
use regular::polygon_area;

/// A ring of points written as `(x, y)`, so a row of the table stays readable.
macro_rules! ring {
    ($(($x:expr, $y:expr)),* $(,)?) => {
        vec![$(Point2 { x: $x, y: $y }),*]
    };
}

/// A polygon that has a triangulation, and its area.
struct Fills {
    name: &'static str,
    outer: Vec<Point2>,
    holes: Vec<Vec<Point2>>,
    area: f64,
}

fn fills() -> Vec<Fills> {
    let square = ring![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    vec![
        Fills { name: "square", outer: square.clone(), holes: Vec::new(), area: 100.0 },
        Fills {
            name: "square clockwise, its first point repeated at the end and a point doubled",
            outer: ring![(0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 10.0), (10.0, 0.0), (0.0, 0.0)],
            holes: Vec::new(),
            area: 100.0,
        },
        Fills {
            name: "square with a square hole",
            outer: square.clone(),
            holes: vec![ring![(4.0, 4.0), (6.0, 4.0), (6.0, 6.0), (4.0, 6.0)]],
            area: 96.0,
        },
        Fills {
            name: "square with three holes in a row",
            outer: square.clone(),
            holes: vec![
                ring![(1.0, 4.0), (2.0, 4.0), (2.0, 6.0), (1.0, 6.0)],
                ring![(4.0, 4.0), (5.0, 4.0), (5.0, 6.0), (4.0, 6.0)],
                ring![(7.0, 4.0), (8.0, 4.0), (8.0, 6.0), (7.0, 6.0)],
            ],
            area: 94.0,
        },
        Fills {
            name: "concave L",
            outer: ring![(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)],
            holes: Vec::new(),
            area: 3.0,
        },
        Fills {
            name: "C with a hole in its lower arm beside the notch",
            outer: ring![
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 3.0),
                (4.0, 3.0),
                (4.0, 7.0),
                (10.0, 7.0),
                (10.0, 10.0),
                (0.0, 10.0)
            ],
            holes: vec![ring![(6.0, 1.0), (9.0, 1.0), (9.0, 2.0), (6.0, 2.0)]],
            area: 73.0,
        },
        Fills {
            name: "comb of teeth with a hole in the spine",
            outer: ring![
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 5.0),
                (9.0, 5.0),
                (9.0, 1.0),
                (7.0, 1.0),
                (7.0, 5.0),
                (6.0, 5.0),
                (6.0, 1.0),
                (4.0, 1.0),
                (4.0, 5.0),
                (3.0, 5.0),
                (3.0, 1.0),
                (1.0, 1.0),
                (1.0, 5.0),
                (0.0, 5.0)
            ],
            holes: vec![ring![(2.0, 0.25), (8.0, 0.25), (8.0, 0.75), (2.0, 0.75)]],
            area: 26.0 - 3.0,
        },
        Fills {
            name: "a straight run of points along a side",
            outer: ring![(0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
            holes: Vec::new(),
            area: 100.0,
        },
        // the section of a tube laid fine: 1225 points round each wall, laid in one walk round the ring
        Fills {
            name: "the section of a tube, 1225 points round each wall",
            outer: circle(Point2 { x: 0.0, y: 0.0 }, 20.0, 1225),
            holes: vec![circle(Point2 { x: 0.0, y: 0.0 }, 16.0, 1225)],
            area: polygon_area(20.0, 1225) - polygon_area(16.0, 1225),
        },
        // a hole near the wall: the angles about its middle are far from even round the outline
        Fills {
            name: "a ring whose hole stands near its wall",
            outer: circle(Point2 { x: 0.0, y: 0.0 }, 20.0, 96),
            holes: vec![circle(Point2 { x: 14.0, y: 0.0 }, 4.0, 40)],
            area: polygon_area(20.0, 96) - polygon_area(4.0, 40),
        },
    ]
}

/// `count` points evenly round a circle of `radius` about `centre`, counter-clockwise.
fn circle(centre: Point2, radius: f64, count: u32) -> Vec<Point2> {
    (0..count)
        .map(|k| {
            let a = core::f64::consts::TAU * f64::from(k) / f64::from(count);
            Point2 { x: centre.x + radius * a.cos(), y: centre.y + radius * a.sin() }
        })
        .collect()
}

/// What is wrong with the triangles of a polygon, if anything.
fn faults(row: &Fills, triangles: &[Triangle2]) -> Vec<String> {
    let mut found = Vec::new();
    let covered: f64 = triangles.iter().map(|t| t.signed_area()).sum();
    if (covered - row.area).abs() > 1e-9 {
        found.push(format!("{}: triangles cover {covered}, the polygon {}", row.name, row.area));
    }
    for t in triangles {
        if t.signed_area() <= 0.0 {
            found.push(format!("{}: a triangle turns clockwise or has no area: {t:?}", row.name));
        }
        let [first, second, third] = t.corners.map(|c| c.point.to_vec());
        let centre = Point2 { x: 0.0, y: 0.0 } + (first + second + third) * (1.0 / 3.0);
        if !ring_holds(&row.outer, centre) || row.holes.iter().any(|h| ring_holds(h, centre)) {
            found.push(format!("{}: a triangle lies outside the material: {t:?}", row.name));
        }
        for corner in t.corners {
            let given = match corner.from.ring {
                Ring::Outer => row.outer.get(corner.from.index),
                Ring::Hole { index } => row.holes.get(index).and_then(|h| h.get(corner.from.index)),
            };
            if given.is_none_or(|p| p.distance(corner.point) > 0.0) {
                found.push(format!("{}: a corner does not trace back to its point: {corner:?}", row.name));
            }
        }
    }
    found
}

#[test]
fn every_polygon_of_the_table_is_covered_once() {
    let mut failures = Vec::new();
    for row in fills() {
        match triangulate(&row.outer, &row.holes) {
            Ok(triangles) => failures.extend(faults(&row, &triangles)),
            Err(why) => failures.push(format!("{}: refused: {why:?}", row.name)),
        }
        let area_check = ring_area(&row.outer).abs() - row.holes.iter().map(|h| ring_area(h).abs()).sum::<f64>();
        assert!((area_check - row.area).abs() < 1e-9, "{}: the table's own area is wrong", row.name);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A polygon that has no triangulation, and why.
struct Refused {
    name: &'static str,
    outer: Vec<Point2>,
    holes: Vec<Vec<Point2>>,
    why: TriangulateRefusal,
}

fn refused() -> Vec<Refused> {
    let square = ring![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    vec![
        Refused {
            name: "two points",
            outer: ring![(0.0, 0.0), (1.0, 0.0)],
            holes: Vec::new(),
            why: TriangulateRefusal::TooFewPoints { ring: Ring::Outer, points: 2 },
        },
        Refused {
            name: "three points, one of them twice",
            outer: ring![(0.0, 0.0), (1.0, 0.0), (1.0, 0.0), (0.0, 0.0)],
            holes: Vec::new(),
            why: TriangulateRefusal::TooFewPoints { ring: Ring::Outer, points: 2 },
        },
        Refused {
            name: "points on one line",
            outer: ring![(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)],
            holes: Vec::new(),
            why: TriangulateRefusal::NoArea { ring: Ring::Outer },
        },
        Refused {
            name: "a NaN point",
            outer: ring![(0.0, 0.0), (f64::NAN, 0.0), (1.0, 1.0)],
            holes: Vec::new(),
            why: TriangulateRefusal::NotFinite { ring: Ring::Outer },
        },
        Refused {
            name: "a hole of two points",
            outer: square.clone(),
            holes: vec![ring![(4.0, 4.0), (5.0, 5.0)]],
            why: TriangulateRefusal::TooFewPoints { ring: Ring::Hole { index: 0 }, points: 2 },
        },
        Refused {
            name: "a hole outside the outline",
            outer: square.clone(),
            holes: vec![
                ring![(4.0, 4.0), (6.0, 4.0), (6.0, 6.0), (4.0, 6.0)],
                ring![(20.0, 20.0), (21.0, 20.0), (21.0, 21.0)],
            ],
            why: TriangulateRefusal::HoleOutside { hole: 1 },
        },
        Refused {
            name: "a hole crossing the outline",
            outer: square.clone(),
            holes: vec![ring![(8.0, 4.0), (12.0, 4.0), (12.0, 6.0), (8.0, 6.0)]],
            why: TriangulateRefusal::HoleNotBridged { hole: 0 },
        },
        Refused {
            name: "an outline crossing itself",
            outer: ring![(0.0, 0.0), (2.0, 2.0), (2.0, 0.0), (0.0, 1.0)],
            holes: Vec::new(),
            why: TriangulateRefusal::Crossing,
        },
    ]
}

#[test]
fn every_polygon_without_a_triangulation_is_refused_with_its_reason() {
    let mut failures = Vec::new();
    for row in refused() {
        let got = triangulate(&row.outer, &row.holes);
        if got.as_ref().err() != Some(&row.why) {
            failures.push(format!("{}: expected {:?}, got {got:?}", row.name, row.why));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_triangulate_refusal_speaks_as_a_refusal() {
    let all = [
        TriangulateRefusal::TooFewPoints { ring: Ring::Outer, points: 2 },
        TriangulateRefusal::NotFinite { ring: Ring::Hole { index: 3 } },
        TriangulateRefusal::NoArea { ring: Ring::Outer },
        TriangulateRefusal::HoleOutside { hole: 0 },
        TriangulateRefusal::HoleNotBridged { hole: 0 },
        TriangulateRefusal::Crossing,
    ];
    let mut keys = Vec::new();
    for refusal in all {
        let MessageKey::Builtin(key) = refusal.phrase().key else { panic!("{refusal:?} speaks with a plugin's key") };
        assert!(key.as_str().starts_with("mesh-triangulate-"), "{refusal:?}: {}", key.as_str());
        assert_eq!(refusal.tone(), Tone::Refusal);
        keys.push(key.as_str());
    }
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), all.len(), "two refusals share a key: {keys:?}");
}

#[test]
fn a_polygon_in_space_is_laid_flat_and_triangulated() {
    let square = [
        Point3 { x: 5.0, y: 0.0, z: 0.0 },
        Point3 { x: 5.0, y: 2.0, z: 0.0 },
        Point3 { x: 5.0, y: 2.0, z: 3.0 },
        Point3 { x: 5.0, y: 0.0, z: 3.0 },
    ];
    let flat = flatten(&square).unwrap();
    assert!(ring_area(&flat) > 0.0, "laid flat counter-clockwise about its own normal: {}", ring_area(&flat));
    let triangles = triangulate(&flat, &[]).unwrap();
    let covered: f64 = triangles.iter().map(|t| t.signed_area()).sum();
    assert!((covered - 6.0).abs() < 1e-9, "the 2 x 3 square in the plane x = 5: {covered}");
    let line = [Point3::ORIGIN, Point3 { x: 1.0, y: 1.0, z: 1.0 }, Point3 { x: 2.0, y: 2.0, z: 2.0 }];
    assert!(flatten(&line).is_none(), "points on one line have no plane");
}

/// The outline of a drawing traced: `count` corners round a circle whose radius waves `count / 20` times.
fn traced(count: u32) -> Vec<Point2> {
    let waves = f64::from(count) / 20.0;
    (0..count)
        .map(|k| {
            let a = core::f64::consts::TAU * f64::from(k) / f64::from(count);
            let radius = 50.0 + (a * waves).sin();
            Point2 { x: radius * a.cos(), y: radius * a.sin() }
        })
        .collect()
}

/// AN EAR IS TRIED AGAINST THE CORNERS WITHIN ITS WIDTH ALONE: an outline of eight times the corners is cut trying at
/// most half of the sixty four times as many corners an ear tried against every corner takes (31 times measured).
/// Reported behaviour: the fill of a region of an imported drawing held every frame of the view.
#[test]
fn an_outline_of_eight_times_the_corners_does_not_cost_the_square_of_it() {
    let tried = |count: u32| {
        let outline = traced(count);
        let done = qymcad_math::work::counted(|| triangulate(&outline, &[]));
        let triangles = done.answer.expect("the outline is cut");
        let covered: f64 = triangles.iter().map(|t| t.signed_area()).sum();
        assert!((covered - ring_area(&outline)).abs() < 1e-6, "{count}: the triangles cover {covered}");
        done.work.of(qymcad_math::work::WorkKind::CornerTried)
    };
    let few = tried(500);
    let many = tried(4000);
    assert!(few > 0, "GUARD: the corners tried are counted");
    assert!(many <= 32 * few, "{many} corners tried on 4000 corners against {few} on 500");
}
