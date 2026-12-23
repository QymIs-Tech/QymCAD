//! PASSES ASIDE LEAVE NO WALL OF THE STOCK STANDING round what a contour cuts outside: over shapes, stocks round and
//! square, stepovers and both directions every place of the stock farther from the part than what one stepover may
//! leave is under the flat of the cutter at the last level, and the cutter comes nowhere nearer the part than along
//! its walls. With one pass alone a bar round a hexagon keeps such a wall, and the path without passes aside is the
//! end of the path with them: the walls are cut alike.

use qymcad_curve2::{Contour, Curve, Segment2};
use qymcad_math::{Angle, Length, Point2, Point3, Span2, Vec2, tol};
use qymcad_toolpath::{
    Aside, Direction, MoveKind, ProfileJob, ProfileRefusal, Side, StepDown, Stepover, StockOutline, Tabs, TabsSpec,
    Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// The radius of the cutter of the kit, mm.
const RADIUS: f64 = 3.0;
/// The bottom of the heights of the kit.
const BOTTOM: f64 = -7.0;
/// How far apart the places of the stock are asked, mm.
const APART: f64 = 0.5;

/// The hexagon `across` its flats about `middle`.
fn hexagon(middle: Point2, across: f64) -> Contour<usize> {
    let r = across / 3.0_f64.sqrt();
    let corners: Vec<Point2> =
        (0..6_u32).map(|k| middle + Vec2::at_heading(Angle::degrees(60.0 * f64::from(k))) * r).collect();
    kit::polygon(&corners)
}

/// A stock and what is cut round in it.
struct Case {
    name: &'static str,
    stock: StockOutline,
    parts: Vec<Contour<usize>>,
}

fn cases() -> Vec<Case> {
    let bar = |radius| StockOutline::Round { centre: Point2::ORIGIN, radius: Length::mm(radius) };
    let block = |x: f64, y: f64| StockOutline::Square(Span2 { min: Point2 { x: -x, y: -y }, max: Point2 { x, y } });
    let at = |x: f64| Point2 { x, y: 0.0 };
    vec![
        Case { name: "a hexagon in a bar", stock: bar(22.0), parts: vec![hexagon(Point2::ORIGIN, 24.0)] },
        Case { name: "a hexagon in a wide bar", stock: bar(45.0), parts: vec![hexagon(Point2::ORIGIN, 24.0)] },
        Case { name: "a hexagon aside in a block", stock: block(40.0, 25.0), parts: vec![hexagon(at(-12.0), 20.0)] },
        Case {
            name: "two hexagons in a block",
            stock: block(45.0, 25.0),
            parts: vec![hexagon(at(-20.0), 20.0), hexagon(at(20.0), 20.0)],
        },
        Case { name: "a square in a tight block", stock: block(16.0, 16.0), parts: vec![kit::square(30.0)] },
    ]
}

/// The places of the stock of `case`, on a grid.
fn places(case: &Case) -> Vec<Point2> {
    let steps = || (-100..=100_i32).map(|at| f64::from(at) * APART);
    let holds = |p: &Point2| match case.stock {
        StockOutline::Round { centre, radius } => centre.distance(*p) <= radius.mm,
        StockOutline::Square(span) => p.x >= span.min.x && p.x <= span.max.x && p.y >= span.min.y && p.y <= span.max.y,
    };
    steps().flat_map(|x| steps().map(move |y| Point2 { x, y })).filter(holds).collect()
}

/// How far `p` stands from the nearest part of `parts`; below zero inside one.
fn off(parts: &[Contour<usize>], p: Point2) -> f64 {
    let of = |part: &Contour<usize>| {
        let far = part.distance_to(p).expect("a part of some edges");
        if part.contains(p) { -far } else { far }
    };
    parts.iter().map(of).fold(f64::INFINITY, f64::min)
}

/// The ways of the centre of the cutter at the bottom of `path`, each move by the places it is laid through.
fn at_the_bottom(path: &Toolpath) -> Vec<Vec<Point3>> {
    let cuts = path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut);
    let laid = cuts.map(|leg| leg.laid(tol::SAG_MIN).expect("a move from where the one before ended"));
    laid.filter(|way| way.iter().all(|p| (p.z - BOTTOM).abs() <= tol::SAME_POINT.mm)).collect()
}

/// The places of the stock of `case` still standing after `path`, clear of the part by more than `clear`.
fn standing(case: &Case, path: &Toolpath, clear: f64) -> Vec<Point2> {
    let cut = at_the_bottom(path);
    let covered = |p: Point2| {
        cut.iter().flat_map(|way| way.windows(2)).any(|pair| match pair {
            [from, to] => near(p, Segment2 { from: from.flat(), to: to.flat() }) <= RADIUS + tol::HELD.mm,
            _ => false,
        })
    };
    places(case).into_iter().filter(|p| off(&case.parts, *p) > clear && !covered(*p)).collect()
}

/// How far `p` stands from the straight way `way`.
fn near(p: Point2, way: Segment2) -> f64 {
    Curve::Line(way).nearest(p).point.distance(p)
}

/// The path round the parts of `case`, with passes `stepover` apart; one pass for none.
fn path(case: &Case, stepover: Option<f64>, direction: Direction) -> Toolpath {
    let laid = kit::sided(&case.parts, Side::Outside);
    let aside = stepover
        .map(|step| Aside { stock: case.stock, stepover: Stepover::new(Length::mm(step)).expect("a stepover") });
    let step_down = StepDown::new(Length::mm(4.0)).expect("a step");
    let job = ProfileJob { aside, step_down, ..kit::job(&laid, direction, kit::direct()) };
    job.toolpath().unwrap_or_else(|why| panic!("{}: {why:?}", case.name))
}

#[test]
fn passes_aside_leave_no_place_of_the_stock_standing_and_cut_no_part() {
    let mut wrong = Vec::new();
    for case in cases() {
        for stepover in [1.2, 2.4, RADIUS] {
            for direction in [Direction::Climb, Direction::Conventional] {
                let laid = path(&case, Some(stepover), direction);
                let left = standing(&case, &laid, tol::HELD.mm);
                if let Some(first) = left.first() {
                    wrong.push(format!(
                        "{}, {stepover}, {direction:?}: {} places left, {first:?}",
                        case.name,
                        left.len()
                    ));
                }
                let fed = kit::samples(&laid, &[MoveKind::Cut, MoveKind::Ramp, MoveKind::Plunge]);
                if let Some(into) = fed.iter().find(|p| off(&case.parts, p.flat()) < RADIUS - tol::OFFSET.mm) {
                    wrong.push(format!("{}, {stepover}, {direction:?}: cuts the part at {into:?}", case.name));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn one_pass_round_a_hexagon_leaves_a_wall_of_the_bar_and_the_walls_are_cut_as_with_passes_aside() {
    let all = cases();
    let case = all.first().expect("the hexagon in a bar");
    let one = path(case, None, Direction::Climb);
    // the middle of a flat stands 12 mm off the axis, the bar 22: the kerf of 6 mm leaves 4 mm of it
    assert!(!standing(case, &one, tol::HELD.mm).is_empty(), "GUARD: one pass leaves no wall");
    let many = path(case, Some(2.4), Direction::Climb);
    let walls = |path: &Toolpath| path.moves().iter().filter(|step| step.kind() == MoveKind::Cut).count();
    let tail = many.moves().len().checked_sub(one.moves().len()).expect("more moves with passes aside");
    assert!(walls(&many) > walls(&one), "no pass aside is cut");
    assert_eq!(many.moves().get(tail..), Some(one.moves()), "the walls are cut in another way");
}

#[test]
fn passes_aside_stop_at_the_tops_of_the_tabs_so_what_they_hold_to_stays() {
    let all = cases();
    let case = all.first().expect("the hexagon in a bar");
    let laid = kit::sided(&case.parts, Side::Outside);
    let tabs = Tabs::new(TabsSpec { count: 2, width: Length::mm(4.0), height: Length::mm(1.5) }).expect("tabs");
    let aside = Aside { stock: case.stock, stepover: Stepover::new(Length::mm(2.4)).expect("a stepover") };
    let job = ProfileJob { aside: Some(aside), tabs: Some(tabs), ..kit::job(&laid, Direction::Climb, kit::direct()) };
    let path = job.toolpath().expect("a contour with tabs");
    let fed = kit::samples(&path, &[MoveKind::Cut, MoveKind::Ramp, MoveKind::Plunge]);
    let low = |p: &&Point3| p.z < BOTTOM + 1.5 - tol::SAME_POINT.mm;
    let far = fed.iter().filter(low).find(|p| off(&case.parts, p.flat()) > RADIUS + tol::OFFSET.mm);
    assert_eq!(far, None, "a pass aside goes under the tops of the tabs");
}

#[test]
fn passes_aside_a_stepover_is_far_too_small_for_are_refused() {
    let all = cases();
    let case = all.first().expect("the hexagon in a bar");
    let laid = kit::sided(&case.parts, Side::Outside);
    let aside = Aside { stock: case.stock, stepover: Stepover::new(Length::mm(0.01)).expect("a stepover") };
    let job = ProfileJob { aside: Some(aside), ..kit::job(&laid, Direction::Climb, kit::direct()) };
    assert_eq!(job.toolpath(), Err(ProfileRefusal::TooManyAside { most: 1000 }));
}
