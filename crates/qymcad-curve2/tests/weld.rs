//! `weld::Grid` over the inputs that broke the grids before (not a number, infinite, past every coordinate, a cell of
//! no size), `weld::chains` over edges given in any order and either way round, and `weld::stitched` walking the edges
//! of a sketch as the sketch stitches them.

use qymcad_curve2::weld::{EdgeEnds, Grid, LeftWhy, Run, RunEnd, RunStep, Way, WeldRefusal, chains, stitched};
use qymcad_curve2::{Arc2, Closure, Curve, Segment2, Sweep, TaggedEdge};
use qymcad_math::{Angle, Length, Point2, tol};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

macro_rules! segment {
    ($from:expr => $to:expr, $tag:expr) => {
        TaggedEdge { curve: Curve::Line(Segment2 { from: $from, to: $to }), tag: $tag }
    };
}

/// What welding a point must give.
#[derive(Debug, PartialEq)]
enum Want {
    Slot(usize),
    NotFinite,
    OutOfRange,
}

/// A point welded in turn into one grid, and what it must give.
struct Row {
    name: &'static str,
    point: Point2,
    want: Want,
}

#[test]
fn the_weld_grid_refuses_points_with_no_cell_and_never_panics() {
    let weld = tol::WELD.mm;
    let far = tol::MAX_COORD.mm;
    let rows = [
        Row { name: "the origin", point: p!(0.0, 0.0), want: Want::Slot(0) },
        Row { name: "half a weld away", point: p!(0.5 * weld, 0.0), want: Want::Slot(0) },
        Row { name: "the smallest number", point: p!(f64::MIN_POSITIVE, 0.0), want: Want::Slot(0) },
        Row { name: "two welds away", point: p!(2.0 * weld, 0.0), want: Want::Slot(1) },
        Row { name: "not a number", point: p!(f64::NAN, 0.0), want: Want::NotFinite },
        Row { name: "infinite", point: p!(0.0, f64::INFINITY), want: Want::NotFinite },
        Row { name: "minus infinite", point: p!(f64::NEG_INFINITY, 1.0), want: Want::NotFinite },
        Row { name: "1e300", point: p!(1e300, 0.0), want: Want::OutOfRange },
        Row { name: "minus 1e300", point: p!(0.0, -1e300), want: Want::OutOfRange },
        Row { name: "the largest number", point: p!(f64::MAX, f64::MAX), want: Want::OutOfRange },
        Row { name: "past the greatest coordinate", point: p!(2.0 * far, 0.0), want: Want::OutOfRange },
        Row { name: "at the greatest coordinate", point: p!(far, -far), want: Want::Slot(2) },
    ];
    let mut grid = Grid::new(tol::WELD);
    let mut failures = Vec::new();
    for row in &rows {
        let got = match grid.weld(row.point) {
            Ok(slot) => Want::Slot(slot.index()),
            Err(WeldRefusal::NotFinite { .. }) => Want::NotFinite,
            Err(WeldRefusal::OutOfRange { .. }) => Want::OutOfRange,
            Err(WeldRefusal::BadCell { cell }) => panic!("{}: the grid's cell {cell:?} was refused", row.name),
        };
        if got != row.want {
            failures.push(format!("{}: {got:?}, {:?} expected", row.name, row.want));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(grid.len(), 3, "a refused point leaves the grid as it was");
}

#[test]
fn a_grid_with_a_cell_of_no_size_refuses_every_point() {
    for cell in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut grid = Grid::new(Length::mm(cell));
        assert!(matches!(grid.weld(p!(1.0, 1.0)), Err(WeldRefusal::BadCell { .. })), "cell {cell}");
        assert!(grid.is_empty(), "a refused point is not kept, cell {cell}");
    }
    // a cell so fine that the index of a point is past what a float counts one by one
    let mut fine = Grid::new(Length::mm(1e-300));
    assert!(matches!(fine.weld(p!(1.0, 1.0)), Err(WeldRefusal::OutOfRange { .. })));
}

#[test]
fn an_empty_grid_holds_no_point() {
    let empty = Grid::new(tol::WELD);
    let mut other = Grid::new(tol::WELD);
    let slot = other.weld(p!(1.0, 2.0)).expect("a plain point welds");
    assert!(empty.is_empty() && empty.points().is_empty());
    assert_eq!(empty.point(slot), None);
    assert_eq!(other.point(slot), Some(p!(1.0, 2.0)));
}

#[test]
fn points_on_either_side_of_a_cell_border_weld() {
    let mut grid = Grid::new(Length::mm(1.0));
    let left = grid.weld(p!(0.999, -0.001)).expect("welds");
    let right = grid.weld(p!(1.001, 0.001)).expect("welds");
    assert_eq!(left, right);
    let apart = grid.weld(p!(2.5, 0.0)).expect("welds");
    assert_ne!(left, apart);
}

#[test]
fn chains_join_edges_given_in_any_order_and_either_way_round() {
    let corners = [p!(0.0, 0.0), p!(2.0, 0.0), p!(2.0, 2.0), p!(0.0, 2.0)];
    let side = |k: usize| segment!(corners[k] => corners[(k + 1) % 4], u32::try_from(k).unwrap());
    let reversed = |edge: TaggedEdge<u32>| TaggedEdge { curve: edge.curve.reversed(), tag: edge.tag };
    let off = 0.5 * tol::WELD.mm;
    let edges = vec![
        side(2),
        segment!(p!(10.0, 0.0) => p!(11.0, 0.0), 10),
        reversed(side(0)),
        TaggedEdge {
            curve: Curve::Round(Arc2 { centre: p!(-5.0, 0.0), radius: 1.0, start: Angle::ZERO, sweep: Sweep::Whole }),
            tag: 20,
        },
        side(3),
        segment!(p!(11.0 + off, 0.0) => p!(11.0, 1.0), 11),
        segment!(p!(f64::NAN, 0.0) => p!(1.0, 0.0), 30),
        reversed(side(1)),
    ];
    let found = chains(edges, tol::WELD);
    assert_eq!(found.contours.len(), 3, "{:#?}", found.contours);
    let square = found.contours.iter().find(|c| c.edges().len() == 4).expect("the square");
    assert_eq!(square.closure(), Closure::Closed);
    assert!((square.signed_area().abs() - 4.0).abs() <= tol::WELD.mm, "{}", square.signed_area());
    let mut tags: Vec<u32> = square.edges().iter().map(|e| e.tag).collect();
    tags.sort_unstable();
    assert_eq!(tags, vec![0, 1, 2, 3]);
    let open = found.contours.iter().find(|c| c.edges().len() == 2).expect("the open chain");
    assert_eq!(open.closure(), Closure::Open);
    assert!(found.contours.iter().any(|c| c.edges().len() == 1 && c.as_circle().is_some()));
    assert_eq!(found.left.len(), 1);
    assert_eq!(found.left[0].edge.tag, 30);
    assert!(matches!(found.left[0].reason, LeftWhy::Weld(WeldRefusal::NotFinite { .. })));
}

#[test]
fn a_square_grid_welds_points_off_along_both_axes_within_its_cell() {
    let cell = Length::mm(1e-4);
    let (first, off) = (p!(5.0, 5.0), p!(5.0 + 0.9e-4, 5.0 + 0.9e-4));
    let mut square = Grid::square(cell);
    assert_eq!(square.weld(first), square.weld(off), "0.9e-4 off along each axis is within the square of 1e-4");
    let mut round = Grid::new(cell);
    assert_ne!(round.weld(first), round.weld(off), "and 1.27e-4 away, past the round reach");
    assert_ne!(square.weld(first), square.weld(p!(5.0 + 1.1e-4, 5.0)), "1.1e-4 along X is past the square");
}

/// The steps of a run, each the place of its edge and the way taken.
fn steps(run: &Run) -> Vec<RunStep> {
    run.steps.clone()
}

/// A step of a run over edge `edge` the way `way`.
fn step(edge: usize, way: Way) -> RunStep {
    RunStep { edge, way }
}

#[test]
fn a_run_takes_the_first_edge_clockwise_at_a_corner_and_never_grows_backward() {
    let edge = |start: Point2, end: Point2| EdgeEnds { start, end };
    let (origin, right, top_right, top) = (p!(0.0, 0.0), p!(2.0, 0.0), p!(2.0, 2.0), p!(0.0, 2.0));
    // a square cut by its diagonal from (2, 2) to (0, 0), the left side given from its top
    let found = stitched(
        &[
            edge(origin, right),
            edge(right, top_right),
            edge(top_right, origin),
            edge(top_right, top),
            edge(top, origin),
        ],
        tol::WELD,
    );
    assert_eq!(found.left, Vec::new());
    assert_eq!(found.runs.len(), 2, "{:#?}", found.runs);
    // at (2, 2) the diagonal is 45 deg clockwise from the way back down, the top 90: the triangle closes
    assert_eq!(steps(&found.runs[0]), vec![step(0, Way::Along), step(1, Way::Along), step(2, Way::Along)]);
    assert_eq!(found.runs[0].end, RunEnd::Closed);
    // the top and the left side are what is left: open at (0, 0), where every edge is taken
    assert_eq!(steps(&found.runs[1]), vec![step(3, Way::Along), step(4, Way::Along)]);
    assert_eq!(found.runs[1].end, RunEnd::Open);

    // a path of three lines whose middle is given first: the run from the middle goes on from its tip, and the first
    // line is a run of its own
    let (first, second, third, last) = (p!(0.0, 0.0), p!(1.0, 0.0), p!(2.0, 1.0), p!(3.0, 1.0));
    let path = stitched(&[edge(second, third), edge(first, second), edge(last, third)], tol::WELD);
    let runs: Vec<Vec<RunStep>> = path.runs.iter().map(steps).collect();
    assert_eq!(runs, vec![vec![step(0, Way::Along), step(2, Way::Back)], vec![step(1, Way::Along)]]);
    assert!(path.runs.iter().all(|r| r.end == RunEnd::Open));
}

#[test]
fn an_edge_with_an_end_not_a_number_is_left_out_of_the_runs() {
    let found = stitched(
        &[
            EdgeEnds { start: p!(0.0, 0.0), end: p!(1.0, 0.0) },
            EdgeEnds { start: p!(f64::NAN, 0.0), end: p!(1.0, 0.0) },
        ],
        tol::WELD,
    );
    assert_eq!(found.runs.len(), 1);
    assert_eq!(found.left.len(), 1);
    assert_eq!(found.left[0].edge, 1);
    assert!(matches!(found.left[0].why, WeldRefusal::NotFinite { .. }));
}

/// A fixed pseudo-random sequence in 0..1.
struct Seq(u64);

impl Seq {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let top = u32::try_from(self.0 >> 32).unwrap_or(0);
        f64::from(top) / f64::from(u32::MAX)
    }
}

#[test]
fn a_point_is_welded_to_the_slot_a_look_through_all_of_them_finds() {
    let cell = 1e-4;
    let round = |q: Point2, p: Point2| q.distance(p) < cell;
    let square = |q: Point2, p: Point2| (q.x - p.x).abs() < cell && (q.y - p.y).abs() < cell;
    let near_round: &dyn Fn(Point2, Point2) -> bool = &round;
    let near_square: &dyn Fn(Point2, Point2) -> bool = &square;
    for (mut grid, near) in [(Grid::new(Length::mm(cell)), near_round), (Grid::square(Length::mm(cell)), near_square)] {
        let mut s = Seq(11);
        let mut all: Vec<Point2> = Vec::new();
        for _ in 0..5_000 {
            // points strewn over a square 3e-3 mm wide, 30 cells across: many within the reach of one another, many
            // not, and as many across the edges of the cells as inside them
            let p = p!(s.next() * 3e-3, s.next() * 3e-3);
            let by_look = all.iter().position(|q| near(*q, p)).unwrap_or_else(|| {
                all.push(p);
                all.len() - 1
            });
            assert_eq!(grid.weld(p).map(qymcad_curve2::weld::PointSlot::index), Ok(by_look), "the point {p:?}");
        }
        assert!(
            all.len() > 100 && all.len() < 4_000,
            "the lattice welds some points and not others: {} slots",
            all.len()
        );
    }
}
