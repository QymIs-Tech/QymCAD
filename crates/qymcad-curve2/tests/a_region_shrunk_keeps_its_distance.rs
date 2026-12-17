//! A REGION SHRUNK KEEPS ITS DISTANCE, over generated rectangles with a few round islands and with a whole grid of
//! them, and every distance up to past their middle: every point of every loop of the answer stands the distance from
//! the loops of the region; a place of the region farther than the distance from its walls lies in the answer, a
//! place nearer lies in none; the answer is the same asked twice.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Arc2, Contour, Curve, Segment2, Sweep, TaggedEdge};
use qymcad_math::{Angle, Length, Point2, tol};

/// A round island: its centre and radius.
#[derive(Clone, Copy, Debug)]
struct Island {
    centre: Point2,
    radius: f64,
}

/// The size of the rectangle.
#[derive(Clone, Copy, Debug)]
struct Size {
    width: f64,
    height: f64,
}

/// What is shrunk: a rectangle from the origin with its islands, and the distance.
#[derive(Clone, Debug)]
struct Case {
    width: f64,
    height: f64,
    islands: Vec<Island>,
    distance: f64,
}

/// The rectangle of `size` from the origin, counter-clockwise.
fn rectangle(size: Size) -> Contour<u32> {
    let Size { width, height } = size;
    let c = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: width, y: 0.0 },
        Point2 { x: width, y: height },
        Point2 { x: 0.0, y: height },
    ];
    let edges = (0..4)
        .map(|k| TaggedEdge { curve: Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] }), tag: 0 })
        .collect();
    Contour::new(edges).expect("a rectangle")
}

/// The circle of `island`.
fn circle(island: Island) -> Contour<u32> {
    let arc = Arc2 { centre: island.centre, radius: island.radius, start: Angle::ZERO, sweep: Sweep::Whole };
    Contour::new(vec![TaggedEdge { curve: Curve::Round(arc), tag: 1 }]).expect("a circle")
}

/// The islands of a rectangle: up to three circles, each at least 1 mm off the walls and the others.
fn islands(size: Size) -> impl Strategy<Value = Vec<Island>> {
    let Size { width, height } = size;
    prop::collection::vec((0.15..0.85f64, 0.15..0.85f64, 1.0..8.0f64), 0..3).prop_map(move |drawn| {
        let mut kept: Vec<Island> = Vec::new();
        for (u, v, radius) in drawn {
            let island = Island { centre: Point2 { x: u * width, y: v * height }, radius };
            let off_walls = [island.centre.x, island.centre.y, width - island.centre.x, height - island.centre.y]
                .iter()
                .all(|room| *room > radius + 1.0);
            let apart = kept.iter().all(|other| other.centre.distance(island.centre) > other.radius + radius + 1.0);
            if off_walls && apart {
                kept.push(island);
            }
        }
        kept
    })
}

fn case() -> impl Strategy<Value = Case> {
    (20.0..120.0f64, 20.0..120.0f64)
        .prop_flat_map(|(width, height)| {
            (Just(width), Just(height), islands(Size { width, height }), 0.1..(width.min(height) * 0.6))
        })
        .prop_map(|(width, height, islands, distance)| Case { width, height, islands, distance })
}

/// A rectangle with a grid of islands 10 mm apart, each moved a little and of its own radius, the distance about the
/// one at which the islands grown close round the places between them.
fn grid() -> impl Strategy<Value = Case> {
    (2..6u32, 2..6u32)
        .prop_flat_map(|(across, up)| {
            let count = usize::try_from(across * up).expect("a small count");
            let drawn = prop::collection::vec((-0.8..0.8f64, -0.8..0.8f64, 0.5..2.0f64), count);
            (Just(across), drawn, Just(up), 2.5..7.0f64)
        })
        .prop_map(|(across, drawn, up, distance)| {
            let place = |k: u32, off: f64| 10.0 + 10.0 * f64::from(k) + off;
            let islands = (0u32..)
                .zip(drawn)
                .map(|(k, (x, y, radius))| Island {
                    centre: Point2 { x: place(k % across, x), y: place(k / across, y) },
                    radius,
                })
                .collect();
            Case { width: place(across, 0.0), height: place(up, 0.0), islands, distance }
        })
}

/// Every point of the answer at the distance, every place of the grid on its side of it, the answer the same twice.
fn shrunk_as_it_should(case: &Case) -> Result<(), TestCaseError> {
    let region = Region {
        outer: rectangle(Size { width: case.width, height: case.height }),
        holes: case.islands.iter().map(|i| circle(*i)).collect(),
    };
    let shrunk =
        region.shrunk(Length::mm(case.distance)).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let again =
        region.shrunk(Length::mm(case.distance)).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    prop_assert_eq!(&shrunk, &again, "the region shrunk twice gave two answers");
    let reach = tol::OFFSET.mm + tol::SAG_MIN.mm;
    for answer in &shrunk {
        for wall in std::iter::once(&answer.outer).chain(answer.holes.iter()) {
            for p in wall.points(tol::SAG_MIN) {
                let off = region.distance_to(p).unwrap_or(f64::INFINITY);
                prop_assert!(
                    (off - case.distance).abs() <= reach,
                    "a point of the answer stands {} off, not {}",
                    off,
                    case.distance
                );
            }
        }
    }
    // a grid over the rectangle: a place well past the distance is in the answer, one well short of it in none
    let steps = 24;
    for i in 1..steps {
        for j in 1..steps {
            let p = Point2 {
                x: case.width * f64::from(i) / f64::from(steps),
                y: case.height * f64::from(j) / f64::from(steps),
            };
            if !region.contains(p) {
                continue;
            }
            let off = region.distance_to(p).unwrap_or(f64::INFINITY);
            let held = shrunk.iter().any(|answer| answer.contains(p));
            if off > case.distance + 2.0 * reach {
                prop_assert!(held, "a place {} from the walls is not in the region shrunk by {}", off, case.distance);
            } else if off < case.distance - 2.0 * reach {
                prop_assert!(!held, "a place {} from the walls is in the region shrunk by {}", off, case.distance);
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn a_region_shrunk_keeps_its_distance_from_every_wall(case in case()) {
        shrunk_as_it_should(&case)?;
    }

    #[test]
    fn the_places_a_grid_of_islands_closes_round_are_kept(case in grid()) {
        shrunk_as_it_should(&case)?;
    }
}
