//! The free contours of a schema-2 file: every contour of its list that no sketch names is carried over under its id
//! as a free contour of straight curves through its points, closed where it was closed; a contour a sketch names stays
//! the sketch's, and a contour of fewer than two distinct points is no contour.

use qymcad_compat::upgrade;
use qymcad_doc::{FreeContourRec, Id};
use qymcad_math::{Box2, Point2};

use crate::table::id;

/// A document of schema 2 whose list holds a closed square, an open chain, a single point and a contour of a sketch.
const FREE: &str = r#"(
    components: [(id: 1, name: "name-assembly", kind: Assembly, parent: None)],
    root: 1,
    contours: [
        (points: [(x: 0.0, y: 0.0), (x: 10.0, y: 0.0), (x: 10.0, y: 10.0), (x: 0.0, y: 10.0)], closed: true),
        (points: [(x: 0.0, y: 20.0), (x: 5.0, y: 25.0), (x: 10.0, y: 20.0)], closed: false),
        (points: [(x: 3.0, y: 3.0)], closed: false),
        (points: [(x: 50.0, y: 0.0), (x: 60.0, y: 0.0), (x: 60.0, y: 10.0)], closed: true),
    ],
    contour_ids: [40, 41, 42, 43],
    sketches: [(id: 30, name: "Sketch", contour_ids: [43])],
)"#;

#[test]
fn every_contour_no_sketch_names_becomes_a_free_contour_under_its_id() {
    let upgraded = upgrade(FREE.as_bytes(), 2).expect("the file is brought up");
    let free = &upgraded.file.free_contours;
    let ids: Vec<Id<FreeContourRec>> = free.keys().copied().collect();
    assert_eq!(ids, vec![id(40), id(41)], "the square and the chain; not the point, not the sketch's");
    let square = free[&id(40)].contour().expect("the square joins");
    assert_eq!(square.edges().len(), 4);
    assert!((square.signed_area().abs() - 100.0).abs() < 1e-9);
    let chain = free[&id(41)].contour().expect("the chain joins");
    assert_eq!(chain.edges().len(), 2, "an open chain is not closed back");
    let Box2::Spanned(span) = chain.bounds() else { panic!("an empty chain") };
    assert_eq!((span.min, span.max), (Point2 { x: 0.0, y: 20.0 }, Point2 { x: 10.0, y: 25.0 }));
}

/// A document of schema 2 of `count` squares of the contour list, each with the exact edges and their curves the
/// released program kept beside the polyline.
fn squares_with_edges(count: u32) -> String {
    let point = |p: Point2| format!("(x: {:?}, y: {:?})", p.x, p.y);
    let square = |n: u32| {
        let x = f64::from(n) * 20.0;
        let corners = [
            Point2 { x, y: 0.0 },
            Point2 { x: x + 10.0, y: 0.0 },
            Point2 { x: x + 10.0, y: 10.0 },
            Point2 { x, y: 10.0 },
        ];
        let points: Vec<String> = corners.iter().map(|c| point(*c)).collect();
        let edges: Vec<String> = corners
            .iter()
            .zip(corners.iter().cycle().skip(1))
            .map(|(a, b)| format!("Line(a: {}, b: {})", point(*a), point(*b)))
            .collect();
        let sources: Vec<String> = (1..=4).map(|k| (4 * n + k).to_string()).collect();
        format!(
            "(points: [{}], closed: true, edges: [{}], edge_src: [{}])",
            points.join(", "),
            edges.join(", "),
            sources.join(", ")
        )
    };
    let contours: Vec<String> = (0..count).map(square).collect();
    let ids: Vec<String> = (0..count).map(|n| (100_000 + n).to_string()).collect();
    format!(
        r#"(
    components: [(id: 1, name: "name-assembly", kind: Assembly, parent: None)],
    root: 1,
    contours: [{}],
    contour_ids: [{}],
)"#,
        contours.join(",\n"),
        ids.join(", ")
    )
}

#[test]
fn the_exact_edges_kept_beside_a_contour_are_read_by_their_shape_at_once() {
    // Reported behaviour: a sample of 26 335 stored contours did not open in 300 s. Skipped as fields the reader does
    // not name, every bracket of the edges is looked through ahead of it: measured here on 2 000 squares in a debug
    // build, under 0.1 s read by their shape against 13.6 s skipped.
    // The bound of 2 s is held in the tier of time of a release build (`qymcad_math::work::measures_time`).
    let text = squares_with_edges(2_000);
    let began = std::time::Instant::now();
    let upgraded = upgrade(text.as_bytes(), 2).expect("the file is brought up");
    let took = began.elapsed();
    assert_eq!(upgraded.file.free_contours.len(), 2_000, "every square is a free contour");
    assert!(!qymcad_math::work::measures_time() || took.as_secs_f64() < 2.0, "2 000 contours read in {took:?}");
}

/// A document of schema 2 whose one contour holds an exact edge of every kind the released builds wrote.
const EVERY_EDGE: &str = r#"(
    components: [(id: 1, name: "name-assembly", kind: Assembly, parent: None)],
    root: 1,
    contours: [
        (
            points: [(x: 0.0, y: 0.0), (x: 10.0, y: 0.0), (x: 10.0, y: 10.0)],
            closed: true,
            edges: [
                Line(a: (x: 0.0, y: 0.0), b: (x: 10.0, y: 0.0)),
                Arc(a: (x: 10.0, y: 0.0), b: (x: 10.0, y: 10.0), center: (x: 10.0, y: 5.0), ccw: true),
                Circle(center: (x: 5.0, y: 5.0), r: 1.0),
                Oval(centre: (x: 5.0, y: 5.0), major: (x: 2.0, y: 0.0), minor: (x: 0.0, y: 1.0), from: 0.0, sweep: 1.0),
                Cubic(a: (x: 10.0, y: 10.0), c1: (x: 7.0, y: 12.0), c2: (x: 3.0, y: 12.0), b: (x: 0.0, y: 10.0)),
                Spline((knots: [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], poles: [(x: 0.0, y: 10.0), (x: 0.0, y: 7.0), (x: 0.0, y: 3.0), (x: 0.0, y: 0.0)])),
            ],
            edge_src: [1, 2, 3, 4, 5, 6],
        ),
    ],
    contour_ids: [40],
)"#;

#[test]
fn a_contour_with_an_exact_edge_of_every_kind_the_released_builds_wrote_is_read() {
    let upgraded = upgrade(EVERY_EDGE.as_bytes(), 2).expect("the file is brought up");
    assert_eq!(upgraded.file.free_contours.len(), 1);
}
