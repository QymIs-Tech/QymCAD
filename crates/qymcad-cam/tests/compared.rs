//! THE STOCK HELD AGAINST THE PARTS: material over them, material within the tolerance and cuts into them told apart,
//! by floors and by walls, and the worst place of each measured to the nearest place of the part, not down to its
//! floor.

use std::cell::Cell;

use proptest::prelude::{ProptestConfig, prop, prop_assert, proptest};
use qymcad_cam::{CamRefusal, Compared, OffAsk, OffParts, PartsCompared};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Length, Point2, Point3, Span3};
use qymcad_toolpath::{BlockAsk, BlockLeft, CellAt};

/// The side of a cell, mm.
const CELL: f64 = 0.25;
/// The tolerance, mm.
const WITHIN: f64 = 0.1;

/// The box of the bodies.
const SPAN: Span3 = Span3 { min: Point3 { x: -15.0, y: -10.0, z: 0.0 }, max: Point3 { x: 15.0, y: 10.0, z: 12.0 } };

/// A body on a grid of 30 x 20 from 0 up to 12, `top` its height over a place.
fn body(top: impl Fn(Point2) -> f64) -> BlockLeft {
    BlockLeft::topped(BlockAsk { span: SPAN, cell: Length::mm(CELL) }, |at| Some(top(at))).expect("a body")
}

/// The part: a low floor of 2 mm on the left of 0 and a step of 10 mm on the right of it, all over the grid.
fn part(at: Point2) -> f64 {
    if at.x < 0.0 { 2.0 } else { 10.0 }
}

/// The part with `more` over every place of it.
fn raised(more: f64) -> BlockLeft {
    body(|at| part(at) + more)
}

/// A step of the part standing from `x` on.
fn step_from(x: f64) -> BlockLeft {
    body(|at| if at.x < x { 2.0 } else { 10.0 })
}

/// A stock, a place of it along X and what is told of it there.
struct Case {
    name: &'static str,
    left: BlockLeft,
    x: f64,
    wanted: Compared,
}

#[test]
fn a_place_is_told_left_within_or_cut_into() {
    let cases = [
        Case { name: "the part itself", left: raised(0.0), x: -8.0, wanted: Compared::Within },
        Case { name: "0.05 over a floor", left: raised(0.05), x: -8.0, wanted: Compared::Within },
        Case { name: "0.5 over a floor", left: raised(0.5), x: -8.0, wanted: Compared::Left },
        Case { name: "0.05 into a floor", left: raised(-0.05), x: -8.0, wanted: Compared::Within },
        Case { name: "0.5 into a floor", left: raised(-0.5), x: -8.0, wanted: Compared::Gouged },
        Case { name: "1.5 left on a wall", left: step_from(-1.5), x: -1.4, wanted: Compared::Left },
        Case { name: "a wall in the cell beside", left: step_from(-CELL), x: -0.1, wanted: Compared::Within },
        Case { name: "a wall cut into by 2", left: step_from(2.0), x: 1.0, wanted: Compared::Gouged },
    ];
    let parts = PartsCompared::of(&body(part), Length::mm(WITHIN), &|| false).expect("compared");
    for Case { name, left, x, wanted } in cases {
        let cell = left.grid().cell_under(Point2 { x, y: 0.0 }).expect("a cell");
        assert_eq!(parts.at(&left, cell), Some(wanted), "{name}");
    }
}

/// A stock held against the part asked.
struct Against<'a> {
    left: &'a BlockLeft,
    asked: &'a BlockLeft,
}

impl Against<'_> {
    /// The worst places of the stock, wanted to the end.
    fn off(&self) -> OffParts {
        let Against { left, asked } = self;
        qymcad_cam::off_parts(OffAsk { left, asked, stopped: &|| false }).expect("not given up")
    }

    /// How far the place `at` of the stock stands from the part asked, every cell of it tried.
    fn farthest_tried(&self, at: CellAt) -> f64 {
        let Against { left, asked } = self;
        let height = f64::from(left.height(at).expect("a cell"));
        let gap = |one: usize, other: usize| qymcad_value::real(one.abs_diff(other).saturating_sub(1)) * CELL;
        let over = height > f64::from(asked.height(at).expect("a cell"));
        let to = |other: CellAt| {
            let part = f64::from(asked.height(other).expect("a cell"));
            let down = if over { height - part } else { part - height };
            gap(other.column, at.column).hypot(gap(other.row, at.row)).hypot(down.max(0.0))
        };
        // a place cut into a part is as near the air round the block
        let grid = asked.grid();
        let past = (grid.columns() - 1 - at.column).min(grid.rows() - 1 - at.row);
        let air = qymcad_value::real(at.column.min(at.row).min(past)) * CELL;
        grid.cells().map(to).fold(if over { f64::INFINITY } else { air }, f64::min)
    }
}

/// THE WORST PLACE OF A WALL IS AS FAR AS IT IS THICK: 1 mm left along a step 8 mm high reads 1 mm, to a cell, not 8.
#[test]
fn the_most_left_and_the_deepest_cut_are_measured_to_the_nearest_place_of_the_part() {
    let asked = body(part);
    let none = Against { left: &asked, asked: &asked }.off();
    assert!(none.left.is_none() && none.gouged.is_none(), "{none:?}");
    for thick in [0.75, 1.0, 2.0, 3.0] {
        let left =
            Against { left: &step_from(-thick), asked: &asked }.off().left.expect("material left on the wall").by.mm;
        assert!((left - thick).abs() <= CELL + 1e-6, "{thick} mm on a wall reads {left}");
        let gouged =
            Against { left: &step_from(thick), asked: &asked }.off().gouged.expect("a cut into the wall").by.mm;
        assert!((gouged - thick).abs() <= CELL + 1e-6, "{thick} mm into a wall reads {gouged}");
    }
    for deep in [0.05, 0.5, 1.5] {
        let off = Against { left: &raised(-deep), asked: &asked }.off();
        assert!(off.left.is_none(), "{deep}: a part cut too deep everywhere has material left: {off:?}");
        let by = off.gouged.expect("a floor cut too deep").by.mm;
        assert!((by - deep).abs() < 1e-3, "a floor cut {deep} too deep reads {by}");
    }
}

/// The scrap round the parts is material left by its colour, and is not the greatest value left on them.
#[test]
fn the_scrap_round_a_part_is_coloured_and_not_counted() {
    let asked = body(|at| if at.x.abs() < 5.0 && at.y.abs() < 5.0 { 10.0 } else { 0.0 });
    let left = body(|_| 10.0);
    let parts = PartsCompared::of(&asked, Length::mm(WITHIN), &|| false).expect("compared");
    let scrap = left.grid().cell_under(Point2 { x: 12.0, y: 0.0 }).expect("a cell");
    assert_eq!(parts.at(&left, scrap), Some(Compared::Left));
    assert_eq!(Against { left: &left, asked: &asked }.off().left, None);
    assert_eq!(parts.at(&left, CellAt { column: left.grid().columns(), row: 0 }), None);
}

/// WHAT HANGS ON THE WALLS OF A PART IS COUNTED: a corner a round mill left in a window cut through, and a layer on the
/// wall round a part cut out of its frame; a slug cut loose in the window and the frame round the part are not.
#[test]
fn a_corner_left_in_a_window_and_a_layer_on_an_outer_wall_are_counted_and_loose_scrap_is_not() {
    let in_part = |at: Point2| at.x.abs() < 10.0 && at.y.abs() < 8.0;
    let in_window = |at: Point2| at.x.abs() < 6.0 && at.y.abs() < 5.0;
    let asked = body(|at| if in_part(at) && !in_window(at) { 10.0 } else { 0.0 });
    let stock_with = |more: &dyn Fn(Point2) -> bool| {
        let frame = |at: Point2| at.x.abs() > 13.0 || at.y.abs() > 9.0;
        let slug = |at: Point2| at.x.abs() < 1.0 && at.y.abs() < 1.0;
        body(|at| if (in_part(at) && !in_window(at)) || frame(at) || slug(at) || more(at) { 10.0 } else { 0.0 })
    };
    assert_eq!(Against { left: &stock_with(&|_| false), asked: &asked }.off().left, None, "loose scrap is counted");
    // a square of 2 mm in the corner of the window: its far corner is 2 mm from either wall
    let corner = stock_with(&|at| in_window(at) && at.x > 4.0 && at.y > 3.0);
    let by = Against { left: &corner, asked: &asked }.off().left.expect("the corner left").by.mm;
    assert!((by - 2.0).abs() <= CELL + 1e-6, "a corner of 2 mm reads {by}");
    let on_wall = |at: Point2| !in_part(at) && at.x.abs() < 10.5 && at.y.abs() < 8.0;
    let by = Against { left: &stock_with(&on_wall), asked: &asked }.off().left.expect("the layer left").by.mm;
    assert!((by - 0.5).abs() <= CELL + 1e-6, "a layer of 0.5 mm reads {by}");
    // tabs 2 mm high from the layer to the frame and from the slug to the wall of the window
    let tab = |at: Point2| at.y.abs() < 1.5 && (at.x.abs() < 6.0 || (10.5..13.0).contains(&at.x.abs()));
    let whole = stock_with(&on_wall);
    let tabbed = BlockLeft::topped(BlockAsk { span: SPAN, cell: Length::mm(CELL) }, |at| {
        let high = f64::from(whole.height_over(at).unwrap_or(0.0));
        Some(if tab(at) { high.max(2.0) } else { high })
    })
    .expect("a stock on its tabs");
    let by = Against { left: &tabbed, asked: &asked }.off().left.expect("the layer left").by.mm;
    assert!((0.5..=2.0 + 1e-6).contains(&by), "a layer of 0.5 mm and tabs 2 mm high read {by}");
}

/// A CUT INTO A WALL FLUSH WITH THE EDGE OF THE STOCK IS AS DEEP AS IT GOES INTO THE WALL, not as the part is high.
#[test]
fn a_cut_into_a_wall_at_the_edge_of_the_stock_reads_its_depth() {
    let asked = body(|_| 10.0);
    for deep in [0.5, 1.0, 2.0] {
        let left = body(|at| if at.x < -15.0 + deep { 0.0 } else { 10.0 });
        let by = Against { left: &left, asked: &asked }.off().gouged.expect("a cut into the wall").by.mm;
        assert!((by - deep).abs() <= CELL + 1e-6, "{deep} mm into the wall reads {by}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// THE WORST PLACES ARE THOSE EVERY CELL TRIED AGAINST EVERY OTHER GIVES, over parts and stocks of any heights.
    #[test]
    fn the_worst_places_are_those_found_by_trying_every_cell(
        tops in prop::collection::vec(1.0..11.0f64, 30),
        off in prop::collection::vec(-3.0..3.0f64, 30),
    ) {
        let span = Span3 { min: Point3::ORIGIN, max: Point3 { x: 6.0, y: 5.0, z: 12.0 } };
        let laid = |top: &dyn Fn(usize) -> f64| {
            let place = |at: Point2| (0..30).find(|k| {
                let (column, row) = (qymcad_value::real(k % 6), qymcad_value::real(k / 6));
                (column..column + 1.0).contains(&at.x) && (row..row + 1.0).contains(&at.y)
            });
            BlockLeft::topped(BlockAsk { span, cell: Length::mm(CELL) }, |at| place(at).map(top)).expect("a body")
        };
        let asked = laid(&|k| tops[k]);
        let left = laid(&|k| (tops[k] + off[k]).clamp(0.5, 12.0));
        let got = Against { left: &left, asked: &asked }.off();
        let worst = |over: bool| {
            let side = |at: &CellAt| (left.height(*at) > asked.height(*at)) == over && left.height(*at) != asked.height(*at);
            left.grid().cells().filter(side).map(|at| Against { left: &left, asked: &asked }.farthest_tried(at)).fold(0.0, f64::max)
        };
        for (name, got, wanted) in [("left", got.left, worst(true)), ("cut into", got.gouged, worst(false))] {
            let by = got.map_or(0.0, |place| place.by.mm);
            prop_assert!((by - wanted).abs() < 1e-6 || (got.is_none() && wanted <= 0.01), "{name}: {by} of {wanted}");
        }
    }
}

/// A DEEP HOLLOW NOT CUT YET IS MEASURED IN A FEW TENS OF SQUARES A CELL, and is given up at the next row once nobody
/// wants it.
#[test]
fn a_deep_hollow_is_measured_in_little_work_and_given_up_when_asked() {
    let span = Span3 { min: Point3 { x: -30.0, y: -30.0, z: 0.0 }, max: Point3 { x: 30.0, y: 30.0, z: 60.0 } };
    // sides at 45 deg, down to 5 mm over the bottom
    let hollow = |at: Point2| (at.x.abs().max(at.y.abs()) * 2.0).clamp(5.0, 55.0);
    let ask = BlockAsk { span, cell: Length::mm(CELL) };
    let asked = BlockLeft::topped(ask, |at| Some(hollow(at))).expect("a part");
    let left = BlockLeft::topped(ask, |_| Some(58.0)).expect("a stock");
    let done = counted(|| Against { left: &left, asked: &asked }.off());
    let cells = u64::try_from(left.grid().cells().count()).expect("a count");
    let each = done.work.of(WorkKind::SquareOpened) / cells;
    assert!((1..=60).contains(&each), "{each} squares opened a cell");
    let rows = Cell::new(0_u32);
    let stopped = || {
        rows.set(rows.get() + 1);
        rows.get() > 3
    };
    let refused = qymcad_cam::off_parts(OffAsk { left: &left, asked: &asked, stopped: &stopped });
    assert_eq!(refused, Err(CamRefusal::Stopped));
    assert_eq!(rows.get(), 4, "it goes on after it is told to stop");
}
