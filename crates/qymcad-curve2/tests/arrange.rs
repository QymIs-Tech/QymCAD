//! `arrange::regions` over sketches whose regions are known: one loop, islands and nesting, shared and overlapping
//! sides, touching curves, lines hanging in, nothing closed; and the box indices it is built on.

use core::f64::consts::PI;

use qymcad_curve2::arrange::{BoxGrid, BoxPair, LeftReason, Regions, meeting_boxes, regions};
use qymcad_curve2::{BSpline, Closure, Curve, EllipseArc2, Segment2, Sweep};
use qymcad_math::{Angle, Box2, Length, Point2, Span2, Vec2, tol};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{circle, tagged};

/// The box spanned from one corner to another.
macro_rules! boxed {
    ($min:expr => $max:expr) => {
        Box2::Spanned(Span2 { min: $min, max: $max })
    };
}

/// The four sides of the axis-aligned rectangle spanned by two corners.
fn rectangle(span: Span2) -> Vec<Curve> {
    let corners = [span.min, p!(span.max.x, span.min.y), span.max, p!(span.min.x, span.max.y)];
    (0..4).map(|k| line!(corners[k] => corners[(k + 1) % 4])).collect()
}

/// The square of side `2 half` about the origin.
fn square(half: f64) -> Vec<Curve> {
    rectangle(Span2 { min: p!(-half, -half), max: p!(half, half) })
}

/// A region expected: the area inside its outer boundary and how many holes it has.
#[derive(Clone, Copy, Debug)]
struct Want {
    area: f64,
    holes: usize,
}

/// A sketch and its regions, smallest first.
struct Row {
    name: &'static str,
    curves: Vec<Curve>,
    want: Vec<Want>,
}

fn rows() -> Vec<Row> {
    let lens = 2.0 * PI / 3.0 - 0.75_f64.sqrt();
    let corner = (4.0 - PI) / 4.0;
    let plain = |area: f64| Want { area, holes: 0 };
    vec![
        Row { name: "a square", curves: square(1.0), want: vec![plain(4.0)] },
        Row {
            name: "a square with a circle inside",
            curves: [square(2.0), vec![circle(Point2::ORIGIN, 1.0)]].concat(),
            want: vec![plain(PI), Want { area: 16.0, holes: 1 }],
        },
        Row {
            name: "nested squares and a circle",
            curves: [square(5.0), square(3.0), vec![circle(Point2::ORIGIN, 1.0)]].concat(),
            want: vec![plain(PI), Want { area: 36.0, holes: 1 }, Want { area: 100.0, holes: 1 }],
        },
        Row {
            name: "two squares sharing a side, the side drawn twice",
            curves: [
                rectangle(Span2 { min: p!(0.0, 0.0), max: p!(2.0, 2.0) }),
                rectangle(Span2 { min: p!(2.0, 0.0), max: p!(4.0, 2.0) }),
            ]
            .concat(),
            want: vec![plain(4.0), plain(4.0)],
        },
        Row {
            name: "two rectangles overlapping",
            curves: [
                rectangle(Span2 { min: p!(0.0, 0.0), max: p!(3.0, 2.0) }),
                rectangle(Span2 { min: p!(2.0, 0.0), max: p!(5.0, 2.0) }),
            ]
            .concat(),
            want: vec![plain(2.0), plain(4.0), plain(4.0)],
        },
        Row {
            name: "a line across a circle",
            curves: vec![circle(Point2::ORIGIN, 1.0), line!(p!(-2.0, 0.0) => p!(2.0, 0.0))],
            want: vec![plain(PI / 2.0), plain(PI / 2.0)],
        },
        Row {
            name: "a circle touching every side of a square",
            curves: [square(1.0), vec![circle(Point2::ORIGIN, 1.0)]].concat(),
            want: vec![plain(corner), plain(corner), plain(corner), plain(corner), plain(PI)],
        },
        Row {
            name: "two circles crossing",
            curves: vec![circle(Point2::ORIGIN, 1.0), circle(p!(1.0, 0.0), 1.0)],
            want: vec![plain(lens), plain(PI - lens), plain(PI - lens)],
        },
        Row {
            name: "two circles touching from outside",
            curves: vec![circle(Point2::ORIGIN, 1.0), circle(p!(2.0, 0.0), 1.0)],
            want: vec![plain(PI), plain(PI)],
        },
        Row {
            name: "an ellipse cut by a line",
            curves: vec![
                Curve::Oval(EllipseArc2 {
                    centre: Point2::ORIGIN,
                    major: Vec2 { x: 2.0, y: 0.0 },
                    minor: Vec2 { x: 0.0, y: 1.0 },
                    start: Angle::ZERO,
                    sweep: Sweep::Whole,
                }),
                line!(p!(-3.0, 0.0) => p!(3.0, 0.0)),
            ],
            want: vec![plain(PI), plain(PI)],
        },
        Row {
            name: "a line hanging into a square",
            curves: [square(1.0), vec![line!(p!(0.0, -1.0) => p!(0.0, 0.0))]].concat(),
            want: vec![plain(4.0)],
        },
        Row {
            name: "an open chain",
            curves: vec![line!(p!(0.0, 0.0) => p!(1.0, 0.0)), line!(p!(1.0, 0.0) => p!(1.0, 1.0))],
            want: vec![],
        },
        Row { name: "nothing", curves: vec![], want: vec![] },
    ]
}

/// What is wrong with the regions found against the regions wanted.
fn faults(found: &Regions<usize>, want: &[Want]) -> Vec<String> {
    let mut out = Vec::new();
    let mut got: Vec<Want> =
        found.list.iter().map(|r| Want { area: r.outer.signed_area(), holes: r.holes.len() }).collect();
    got.sort_by(|x, y| x.area.total_cmp(&y.area));
    if got.len() != want.len() {
        out.push(format!("{} regions, {} expected: {got:?}", got.len(), want.len()));
    }
    for (have, expected) in got.iter().zip(want) {
        if (have.area - expected.area).abs() > tol::WELD.mm || have.holes != expected.holes {
            out.push(format!("{have:?}, {expected:?} expected"));
        }
    }
    for region in &found.list {
        for contour in std::iter::once(&region.outer).chain(&region.holes) {
            if contour.signed_area() <= 0.0 {
                out.push(format!("a contour runs clockwise: {contour:?}"));
            }
        }
    }
    if !found.left.is_empty() || !found.refused.is_empty() {
        out.push(format!("left {:?}, refused {:?}", found.left, found.refused));
    }
    out
}

#[test]
fn the_regions_of_known_sketches_are_found() {
    let mut failures = Vec::new();
    for row in rows() {
        let found = regions(&tagged(row.curves), tol::WELD);
        failures.extend(faults(&found, &row.want).into_iter().map(|f| format!("{}: {f}", row.name)));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_hole_is_the_island_inside_and_the_island_is_its_own_region() {
    let found = regions(&tagged([square(2.0), vec![circle(Point2::ORIGIN, 1.0)]].concat()), tol::WELD);
    let outer = found.list.iter().find(|r| r.holes.len() == 1).expect("the square with its hole");
    let hole = &outer.holes[0];
    assert!(hole.as_circle().is_some(), "the hole is the circle: {hole:?}");
    assert!(hole.edges().iter().all(|e| e.tag == 4));
    let disc = found.list.iter().find(|r| r.holes.is_empty()).expect("the disc");
    assert_eq!(disc.outer.edges().len(), 1, "a lone circle is one whole edge: {:?}", disc.outer);
    assert!(disc.outer.as_circle().is_some());
    assert_eq!(found.outlines.len(), 2);
}

#[test]
fn a_line_hanging_in_is_no_part_of_the_region_and_cut_sides_join_back() {
    let found = regions(&tagged([square(1.0), vec![line!(p!(0.0, -1.0) => p!(0.0, 0.0))]].concat()), tol::WELD);
    assert_eq!(found.list.len(), 1);
    let outer = &found.list[0].outer;
    assert_eq!(outer.edges().len(), 4, "the bottom side cut by the hanging line is one edge again: {outer:?}");
    let mut tags: Vec<usize> = outer.edges().iter().map(|e| e.tag).collect();
    tags.sort_unstable();
    assert_eq!(tags, vec![0, 1, 2, 3]);
}

#[test]
fn a_curve_that_cannot_be_arranged_is_named_and_the_rest_still_arranged() {
    let mut curves = square(1.0);
    curves.push(line!(p!(f64::NAN, 0.0) => p!(1.0, 1.0)));
    curves.push(circle(p!(1e300, 0.0), 1.0));
    let found = regions(&tagged(curves), tol::WELD);
    assert_eq!(found.list.len(), 1);
    let reasons: Vec<LeftReason> = found.left.iter().map(|l| l.reason).collect();
    assert_eq!(found.left.iter().map(|l| l.index).collect::<Vec<_>>(), vec![4, 5]);
    assert_eq!(reasons, vec![LeftReason::NotFinite, LeftReason::OutOfRange]);
}

#[test]
fn a_tolerance_finer_than_the_weld_or_not_a_number_is_the_weld() {
    for tolerance in [Length::mm(0.0), Length::mm(f64::NAN), Length::mm(-1.0)] {
        let found = regions(&tagged(square(1.0)), tolerance);
        assert_eq!(found.list.len(), 1, "{tolerance:?}");
    }
}

#[test]
fn meeting_boxes_pairs_the_boxes_that_share_a_point() {
    let spanned = |min: Point2, size: f64| Box2::Spanned(Span2 { min, max: p!(min.x + size, min.y + size) });
    let boxes = [
        spanned(p!(0.0, 0.0), 1.0),
        spanned(p!(5.0, 5.0), 1.0),
        Box2::Empty,
        spanned(p!(1.0, 1.0), 1.0),
        spanned(p!(0.5, 10.0), 1.0),
        Box2::Spanned(Span2 { min: p!(f64::NAN, 0.0), max: p!(1.0, 1.0) }),
    ];
    assert_eq!(meeting_boxes(&boxes), vec![BoxPair { first: 0, second: 3 }]);
}

/// How many rectangles a grid holds, and how many to a row.
#[derive(Clone, Copy)]
struct Grid {
    count: u32,
    to_a_row: u32,
}

/// The boxes of the rectangles 10 x 6 of `grid`, 20 apart.
fn rectangles_apart(grid: Grid) -> Vec<Box2> {
    let Grid { count: n, to_a_row: side } = grid;
    (0..n)
        .map(|k| {
            let min = p!(20.0 * f64::from(k % side), 20.0 * f64::from(k / side));
            Box2::Spanned(Span2 { min, max: p!(min.x + 10.0, min.y + 6.0) })
        })
        .collect()
}

/// THE PAIRS OF BOXES OF SEPARATE SHAPES ARE TRIED IN PROPORTION TO THE SHAPES: 2 048 rectangles 20 apart, 64 to a row,
/// try no more than three times 256 times the pairs that 8 do; every box against every box whose X-span it enters
/// tried a column of 64 at a time, 1 826 816 pairs against 416. No two of them meet.
#[test]
fn the_pairs_of_boxes_of_separate_shapes_are_tried_in_proportion_to_the_shapes() {
    let tried = |boxes: &[Box2]| {
        let counted = qymcad_math::work::counted(|| meeting_boxes(boxes));
        assert!(counted.answer.is_empty(), "separate rectangles meet: {:?}", &counted.answer[..1]);
        counted.work.of(qymcad_math::work::WorkKind::PairTried)
    };
    let many = tried(&rectangles_apart(Grid { count: 2_048, to_a_row: 64 }));
    let few = tried(&rectangles_apart(Grid { count: 8, to_a_row: 4 }));
    assert!(many <= few * 3 * 256, "2 048 rectangles tried {many} pairs of boxes, 8 tried {few}");
}

/// THE PAIRS OF BOXES FOUND ARE EVERY PAIR THAT MEETS: on boxes of sizes from a point to past the whole set, empty
/// and with a coordinate that is no number among them, the pairs found are those every pair tried by hand finds.
#[test]
fn the_pairs_of_boxes_found_are_every_pair_that_meets() {
    let mut boxes = Vec::new();
    let sizes = [0.0, 0.5, 2.0, 9.0, 400.0];
    for (k, size) in (0..300_u32).zip(sizes.iter().copied().cycle()) {
        let x = f64::from((k * 37) % 101) * 1.5;
        let y = f64::from((k * 53) % 89) * 1.5;
        boxes.push(Box2::Spanned(Span2 { min: p!(x, y), max: p!(x + size, y + size * 0.3) }));
    }
    boxes.push(Box2::Empty);
    boxes.push(Box2::Spanned(Span2 { min: p!(f64::NAN, 0.0), max: p!(10.0, 10.0) }));
    let meet = |a: &Box2, b: &Box2| match (a, b) {
        (Box2::Spanned(a), Box2::Spanned(b)) => {
            a.min.x <= b.max.x && b.min.x <= a.max.x && a.min.y <= b.max.y && b.min.y <= a.max.y
        }
        (Box2::Empty, _) | (_, Box2::Empty) => false,
    };
    let mut by_hand = Vec::new();
    for first in 0..boxes.len() {
        for second in first + 1..boxes.len() {
            if meet(&boxes[first], &boxes[second]) {
                by_hand.push(BoxPair { first, second });
            }
        }
    }
    assert!(by_hand.len() > 300, "GUARD: the boxes meet often: {}", by_hand.len());
    assert_eq!(meeting_boxes(&boxes), by_hand);
}

#[test]
fn the_box_grid_survives_boxes_with_no_cell_and_finds_its_neighbours() {
    let mut grid: BoxGrid<u32> = BoxGrid::new(Length::mm(1.0));
    grid.put(1, boxed!(p!(0.0, 0.0) => p!(0.5, 0.5)));
    grid.put(2, Box2::Empty);
    grid.put(3, boxed!(p!(f64::NAN, 0.0) => p!(1.0, 1.0)));
    grid.put(4, boxed!(p!(-1e6, -1e6) => p!(1e6, 1e6)));
    grid.put(5, boxed!(p!(1e300, 0.0) => p!(f64::INFINITY, 1.0)));
    grid.put(6, boxed!(p!(1.0, 1.0) => p!(0.0, 0.0)));
    grid.put(7, boxed!(p!(20.0, 20.0) => p!(20.5, 20.5)));
    let query = boxed!(p!(0.2, 0.2) => p!(0.3, 0.3));
    assert_eq!(grid.near(query), vec![1, 3, 4, 5, 6]);
    assert_eq!(grid.near(Box2::Empty), Vec::<u32>::new());
    assert_eq!(grid.near(boxed!(p!(f64::NAN, 0.0) => p!(0.0, 0.0))), vec![1, 3, 4, 5, 6, 7]);
    grid.take(1, boxed!(p!(0.0, 0.0) => p!(0.5, 0.5)));
    grid.take(4, boxed!(p!(-1e6, -1e6) => p!(1e6, 1e6)));
    assert_eq!(grid.near(query), vec![3, 5, 6]);
    let mut coarse: BoxGrid<u32> = BoxGrid::new(Length::mm(0.0));
    coarse.put(1, boxed!(p!(0.0, 0.0) => p!(1.0, 1.0)));
    coarse.put(2, boxed!(p!(50.0, 50.0) => p!(51.0, 51.0)));
    assert_eq!(coarse.near(query), vec![1, 2], "a grid of no cell offers every box");
}

#[test]
fn a_spline_crossing_itself_is_cut_there_and_its_loop_is_a_region() {
    // the cubic Bezier on poles (0, 0), (4, 3), (-1, 3), (3, 0) crosses itself at (1.5, 1.5); its loop encloses
    // sqrt(3) / 10 mm^2
    let poles = vec![p!(0.0, 0.0), p!(4.0, 3.0), p!(-1.0, 3.0), p!(3.0, 0.0)];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let looped = Curve::Spline(BSpline::new(knots, poles, Closure::Open).expect("a clamped cubic Bezier"));
    let found = regions(&tagged(vec![looped]), tol::WELD);
    assert!(found.left.is_empty() && found.refused.is_empty(), "{:?} {:?}", found.left, found.refused);
    assert_eq!(found.list.len(), 1, "{:#?}", found.list);
    let outer = &found.list[0].outer;
    // the area of a spline edge is read off its points laid at the finest sag
    let slack = tol::SAG_MIN.mm * outer.length();
    assert!((outer.signed_area() - 3.0_f64.sqrt() / 10.0).abs() <= slack, "{}", outer.signed_area());
    assert_eq!(outer.edges().len(), 1, "the loop is one piece of the spline, from the crossing round to it");
}

/// THE ISLANDS OF MANY FRAMES GO EACH TO ITS OWN FRAME, found on the grid of the boxes of the regions past 16 outlines:
/// 20 frames of 10 x 10 in a row, 20 apart, each round a circle of radius 2 at its middle, all inside one frame round
/// them - each frame's region holds exactly its own island, the frame round them holds the 20 frames.
#[test]
fn the_islands_of_many_frames_go_each_to_its_own_frame() {
    let mut curves = Vec::new();
    for k in 0..20 {
        let x = f64::from(k) * 20.0;
        curves.extend(rectangle(Span2 { min: p!(x, 0.0), max: p!(x + 10.0, 10.0) }));
        curves.push(circle(p!(x + 5.0, 5.0), 2.0));
    }
    curves.extend(rectangle(Span2 { min: p!(-10.0, -10.0), max: p!(400.0, 20.0) }));
    let found: Regions<usize> = regions(&tagged(curves), tol::WELD);
    let mut faults = Vec::new();
    for k in 0..20 {
        let middle = p!(f64::from(k) * 20.0 + 5.0, 5.0);
        let frame = found.list.iter().find(|r| {
            (r.outer.signed_area().abs() - 100.0).abs() < 1e-6 && {
                let corner = p!(f64::from(k) * 20.0 + 1.0, 1.0);
                r.outer.contains(corner)
            }
        });
        match frame {
            Some(r) if r.holes.len() == 1 && r.holes.iter().all(|h| h.contains(middle)) => {}
            Some(r) => faults.push(format!("frame {k}: {} holes", r.holes.len())),
            None => faults.push(format!("frame {k}: no region")),
        }
    }
    let round = found.list.iter().map(|r| r.holes.len()).max();
    assert!(faults.is_empty() && round == Some(20), "{faults:?}; the most holes of a region {round:?}");
}
