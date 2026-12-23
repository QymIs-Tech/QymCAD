//! `arrange::regions` over sketches whose regions are known: one loop, islands and nesting, shared and overlapping
//! sides, touching curves, lines hanging in, nothing closed; and the box indices it is built on.

use core::f64::consts::PI;

use qymcad_curve2::arrange::{BoxGrid, BoxPair, LeftReason, Pieces, Regions, meeting_boxes, regions, regions_laid};
use qymcad_curve2::{Arc2, BSpline, Closure, CubicBezier, Curve, EllipseArc2, Segment2, Span, Sweep};
use qymcad_math::{Angle, Box2, Length, Point2, Span2, Vec2, tol};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{circle, points, spline, tagged};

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

/// The regions found, smallest first.
fn regions_of(found: &Regions<usize>) -> Vec<Want> {
    let mut got: Vec<Want> =
        found.list.iter().map(|r| Want { area: r.outer.signed_area(), holes: r.holes.len() }).collect();
    got.sort_by(|x, y| x.area.total_cmp(&y.area));
    got
}

/// What is wrong with the regions found against the regions wanted.
fn faults(found: &Regions<usize>, want: &[Want]) -> Vec<String> {
    let mut out = Vec::new();
    let got = regions_of(found);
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
    for (k, region) in found.list.iter().enumerate() {
        let home = found.inside.get(k).copied().flatten().and_then(|at| found.list.get(at));
        let start = region.outer.edges()[0].curve.at(region.outer.edges()[0].curve.range().from);
        if home.is_some_and(|home| home.holes.is_empty() || !home.outer.contains(start)) {
            out.push(format!("region {k} is said to lie in {:?}, which has no hole there", found.inside[k]));
        }
        if !region.holes.is_empty() && !found.inside.contains(&Some(k)) {
            out.push(format!("region {k} has a hole and no region is said to lie in it"));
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

/// A closed curve and the ways it may be drawn a second time on the same place.
struct DrawnAgain {
    name: &'static str,
    first: Curve,
    again: Vec<Curve>,
}

/// A whole circle of radius 2 about the origin, begun at `start`.
fn circle_from(start: Angle) -> Curve {
    Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 2.0, start, sweep: Sweep::Whole })
}

/// A whole ellipse of 3 x 1 about the origin, begun at `start`.
fn oval_from(start: Angle) -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 3.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 1.0 },
        start,
        sweep: Sweep::Whole,
    })
}

/// The closed curves of every kind, each with the same curve begun elsewhere, run the other way, and both.
fn drawn_again() -> Vec<DrawnAgain> {
    let nodes = points(&[[3.0, 0.0], [1.0, 1.5], [-0.5, 2.5], [-3.0, 0.5], [-1.0, -0.8], [0.4, -2.0]]);
    let begun_at = |k: usize| {
        let mut nodes = nodes.clone();
        nodes.rotate_left(k);
        spline(nodes, Closure::Closed)
    };
    let quarter = Angle::degrees(97.0);
    vec![
        DrawnAgain {
            name: "a circle",
            first: circle_from(Angle::ZERO),
            again: vec![
                circle_from(Angle::ZERO),
                circle_from(quarter),
                circle_from(quarter).reversed(),
                circle_from(Angle::ZERO).reversed(),
            ],
        },
        DrawnAgain {
            name: "an ellipse",
            first: oval_from(Angle::ZERO),
            again: vec![
                oval_from(Angle::ZERO),
                oval_from(quarter),
                oval_from(quarter).reversed(),
                oval_from(Angle::ZERO).reversed(),
            ],
        },
        DrawnAgain {
            name: "a spline",
            first: begun_at(0),
            again: vec![begun_at(0), begun_at(1), begun_at(3), begun_at(2).reversed(), begun_at(0).reversed()],
        },
    ]
}

/// A CLOSED CURVE DRAWN TWICE ON ONE PLACE BOUNDS ONE REGION, wherever the second begins and whichever way it runs, and
/// is to a square round it what it is drawn once. Reported behaviour: a drawing of a bird held the outline of each wing twice, the
/// second begun at another point; the two bounded two regions on one place, and the wing could not be extruded.
#[test]
fn a_closed_curve_drawn_twice_bounds_one_region_wherever_the_second_begins() {
    let mut failures = Vec::new();
    for DrawnAgain { name, first, again } in drawn_again() {
        for (laid, pieces) in [("at meetings", Pieces::AtMeetings), ("whole", Pieces::Joined)] {
            let ask = |curves: Vec<Curve>| regions_laid(&tagged(curves), tol::WELD, pieces);
            let once = regions_of(&ask([vec![first.clone()], square(5.0)].concat()));
            let mut copies: Vec<Vec<Curve>> = again.iter().map(|second| vec![second.clone()]).collect();
            copies.push(again.clone());
            for (k, copies) in copies.into_iter().enumerate() {
                let found = ask([vec![first.clone()], copies, square(5.0)].concat());
                let got = regions_of(&found);
                let same = got.len() == 2
                    && got.iter().zip(&once).all(|(a, b)| (a.area - b.area).abs() < 1e-6 && a.holes == b.holes);
                if !same || !found.refused.is_empty() || !found.left.is_empty() {
                    failures.push(format!("{name}, copy {k}, {laid}: {got:?}, refused {:?}", found.refused));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The arch over a chord of 4 mm as one spline of two spans meeting at the knot `pace`: the same way at any pace.
fn arch(pace: f64) -> BSpline {
    let whole =
        CubicBezier { start: p!(-2.0, 0.0), start_pull: p!(-2.0, 3.0), end_pull: p!(2.0, 3.0), end: p!(2.0, 0.0) };
    let cut = BSpline::bezier(whole).inserted(0.3, 3);
    let knots = [vec![0.0; 4], vec![pace; 3], vec![1.0; 4]].concat();
    BSpline::new(knots, cut.poles().to_vec(), Closure::Open).expect("an arch")
}

/// AN OUTLINE OF OPEN CURVES DRAWN TWICE BOUNDS ONE REGION at whatever pace each runs along it, and wherever the second
/// is cut. Reported behaviour: a drawing brought in had each outline cut at its corners, the copy of it also where it
/// began; a copy was not known for one, and the wing it drew bounded nothing.
#[test]
fn an_outline_of_open_curves_drawn_twice_bounds_one_region_at_any_pace() {
    let chord = || line!(p!(-2.0, 0.0) => p!(2.0, 0.0));
    let once = regions_of(&regions(&tagged(vec![Curve::Spline(arch(0.5)), chord()]), tol::WELD));
    assert_eq!(once.len(), 1, "GUARD: the arch closes: {once:?}");
    let copies = |pace: f64| {
        let copy = arch(pace);
        let cut = |from: f64, to: f64| Curve::Spline(copy.piece(Span { from, to }).expect("a piece"));
        vec![
            vec![Curve::Spline(copy.clone())],
            vec![Curve::Spline(copy.reversed())],
            vec![cut(0.0, 0.4), cut(0.4, 1.0)],
            vec![cut(0.6, 1.0).reversed(), cut(0.0, 0.6)],
        ]
    };
    let mut failures = Vec::new();
    for pace in [0.1, 0.3, 0.5, 0.85] {
        for (k, copy) in copies(pace).into_iter().enumerate() {
            let found =
                regions(&tagged([vec![Curve::Spline(arch(0.5)), chord()], copy, vec![chord()]].concat()), tol::WELD);
            let got = regions_of(&found);
            if got.len() != 1 || (got[0].area - once[0].area).abs() > 1e-6 || !found.refused.is_empty() {
                failures.push(format!("pace {pace}, copy {k}: {got:?}, refused {:?}", found.refused));
            }
        }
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

/// LETTERS INSIDE PLATES ARE TRIED IN PROPORTION TO THE DRAWING: a plate round every 32 small boxes and a frame round
/// all of them, four times the drawing trying no more than five times the pairs. On cells of one size a plate lay on
/// more cells than a box is put on, and was offered for every box of the drawing.
#[test]
fn the_pairs_of_small_boxes_inside_large_ones_are_tried_in_proportion_to_the_drawing() {
    let drawing = |plates: u32| -> Vec<Box2> {
        let across = f64::from(plates) * 100.0;
        let mut boxes = vec![boxed!(p!(-1.0, -1.0) => p!(across, 101.0))];
        for plate in 0..plates {
            let x = f64::from(plate) * 100.0;
            boxes.push(boxed!(p!(x, 0.0) => p!(x + 90.0, 90.0)));
            for letter in 0..32_u32 {
                let at = p!(x + 2.0 + 10.0 * f64::from(letter % 8), 2.0 + 20.0 * f64::from(letter / 8));
                boxes.push(Box2::Spanned(Span2 { min: at, max: p!(at.x + 1.0, at.y + 2.0) }));
            }
        }
        boxes
    };
    let tried = |plates: u32| {
        let boxes = drawing(plates);
        let counted = qymcad_math::work::counted(|| meeting_boxes(&boxes));
        let small = usize::try_from(plates).expect("a count") * 32;
        // every letter meets its plate and the frame, every plate the frame
        assert_eq!(counted.answer.len(), 2 * small + small / 32, "{plates} plates");
        counted.work.of(qymcad_math::work::WorkKind::PairTried)
    };
    let (few, many) = (tried(16), tried(64));
    assert!(many <= few * 5, "64 plates tried {many} pairs of boxes, 16 tried {few}");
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
