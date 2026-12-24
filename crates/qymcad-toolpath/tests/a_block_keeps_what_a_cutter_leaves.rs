//! THE BLOCK AS IT IS LEFT: heights only fall and never under the bottom, in any order of the cuts, a cut made twice is
//! a cut made once, a copy shares every tile a cut did not lower, and a pocket cleared takes off what the cutter
//! covers.

use proptest::prelude::*;
use qymcad_curve2::Winding;
use qymcad_math::{Length, Point2, Point3, Span3, work};
use qymcad_mesh::Triangle3;
use qymcad_threads::{ThreadCount, ThreadPool};
use qymcad_toolpath::{
    ArcTo, BlockAsk, BlockLeft, BlockRefusal, Bottom, CellAt, Column, Course, CutDone, CutterSwept, Gap, Helix, Reach,
    Sweep3, SweepTurn, TileMaterial, TilePlace,
};

/// The box of the block of the probes: 40 x 30 x 10 with its top at 0.
const BOX: Span3 = Span3 { min: Point3 { x: -5.0, y: 2.0, z: -10.0 }, max: Point3 { x: 35.0, y: 32.0, z: 0.0 } };

/// A block 40 x 30 x 10 with its top at 0, in cells of `cell`.
fn block(cell: f64) -> BlockLeft {
    BlockLeft::whole(BlockAsk { span: BOX, cell: Length::mm(cell) }).expect("a block")
}

/// A cut, straight or turning, that may run off the block and under its bottom, of a flat cutter or a ball.
fn cut() -> impl Strategy<Value = Sweep3> {
    let place = || (-10.0..40.0, -5.0..40.0, -12.0..2.0).prop_map(|(x, y, z)| Point3 { x, y, z });
    let way = (place(), place(), any::<bool>()).prop_map(|(from, to, turning)| {
        // half a turn about the middle of the two ends
        let arc = ArcTo { to, centre: from.flat().lerp(to.flat(), 0.5), turn: Winding::CounterClockwise };
        Helix::new(from, &arc).filter(|_| turning).map_or(Course::Straight { from, to }, Course::Round)
    });
    (way, 0.5..6.0, any::<bool>(), 0.2..=1.0).prop_map(|(course, radius, ball, upto)| {
        let radius = Length::mm(radius);
        let bottom = if ball { Bottom::Rounded { corner: radius } } else { Bottom::Flat };
        Sweep3::new(course, CutterSwept { radius, bottom }).upto(upto)
    })
}

/// The heights of every cell.
fn heights(left: &BlockLeft) -> Vec<f32> {
    left.grid().cells().map(|at| left.height(at).expect("a cell of the grid")).collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn every_cell_stands_at_the_lowest_of_the_cuts_over_its_middle_in_any_order(
        cuts in proptest::collection::vec(cut(), 1..6),
    ) {
        let mut left = block(0.5);
        for one in &cuts {
            left.cut(one);
        }
        for at in left.grid().cells() {
            let middle = left.grid().middle_of(at);
            let lowest = cuts.iter().filter_map(|one| one.lowest_over(middle)).fold(0.0, f64::min).max(-10.0);
            let held = f64::from(left.height(at).expect("a cell"));
            prop_assert!((held - lowest).abs() < 1e-5, "{at:?}: {held} against {lowest}");
        }
        let mut turned = block(0.5);
        for one in cuts.iter().rev() {
            turned.cut(one);
        }
        prop_assert_eq!(heights(&left), heights(&turned), "the order of the cuts changes what is left");
        let again: u32 = cuts.iter().map(|one| left.cut(one).lowered).sum();
        prop_assert_eq!(again, 0, "a cut made twice takes off more than once");
    }

    #[test]
    fn a_copy_shares_the_tiles_a_cut_did_not_lower_and_keeps_its_own_heights(one in cut()) {
        let whole = block(0.2);
        let before = heights(&whole);
        let mut left = whole.clone();
        let done = left.cut(&one);
        prop_assert_eq!(&heights(&whole), &before, "a cut of a copy lowered the block it was copied from");
        let mut lowered = 0_u32;
        for at in left.grid().cells() {
            lowered += u32::from(left.height(at) < whole.height(at));
        }
        prop_assert_eq!(done.lowered, lowered);
        for (tile, kept) in left.tiles().iter().zip(whole.tiles()) {
            prop_assert_eq!(std::sync::Arc::ptr_eq(tile, kept), tile == kept, "a tile is copied with nothing lowered in it");
        }
    }
}

/// A roof over the block: its ridge along Y in the middle at `ridge`, its eaves at the bottom.
fn roof(ridge: f64) -> Vec<Triangle3> {
    let at = |x: f64, y: f64, z: f64| Point3 { x, y, z };
    let slope = |eaves: f64| {
        let (low, far) = (at(eaves, 2.0, -10.0), at(eaves, 32.0, -10.0));
        let (top, end) = (at(15.0, 2.0, ridge), at(15.0, 32.0, ridge));
        [Triangle3 { corners: [low, top, end] }, Triangle3 { corners: [low, end, far] }]
    };
    [slope(-5.0), slope(35.0)].concat()
}

/// A body is read off its triangles over every cell, with no crack along the sides they share, the order and the way
/// round of their corners aside; drawn in, it stands nowhere over itself and lower by what it falls along the way.
#[test]
fn a_body_stands_on_the_grid_as_its_triangles_do_and_drawn_in_it_stands_inside() {
    let left = block(0.5);
    let triangles = roof(-2.0);
    let body = left.standing(&triangles, None);
    let turned: Vec<Triangle3> = triangles
        .iter()
        .rev()
        .map(|one| Triangle3 { corners: [one.corners[1], one.corners[0], one.corners[2]] })
        .collect();
    assert_eq!(heights(&body), heights(&left.standing(&turned, None)));
    let over = |x: f64, ridge: f64| ridge - 8.0 * (x - 15.0).abs() / 20.0;
    for at in body.grid().cells() {
        let wanted = over(body.grid().middle_of(at).x, -2.0);
        let held = f64::from(body.height(at).expect("a cell"));
        assert!((held - wanted).abs() < 1e-5, "{at:?}: {held} of {wanted}");
    }
    // by 0.6 mm and a cell more: three cells of 0.5
    let inside = body.drawn_in(Length::mm(0.6));
    for at in inside.grid().cells() {
        let middle = inside.grid().middle_of(at);
        let off = [at.column, at.row, 79 - at.column, 59 - at.row].into_iter().min().expect("four sides");
        let wanted = if off < 3 { -10.0 } else { over(middle.x, -2.0) - 1.5 * 0.4 };
        let held = f64::from(inside.height(at).expect("a cell"));
        assert!((held - wanted).abs() < 1e-5, "{at:?}: {held} of {wanted}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn what_a_cutter_meets_is_what_it_would_take_off(first in cut(), one in cut()) {
        let mut left = block(0.5);
        left.cut(&first);
        let before = heights(&left);
        let met = left.met(&one);
        prop_assert_eq!(&heights(&left), &before, "a look took material off");
        prop_assert_eq!(met, left.cut(&one));
    }
}

/// A turn whose ring leaves a hole narrower than a cell: the cell both its sides reach into is met once.
#[test]
fn a_cell_both_sides_of_a_turn_reach_is_met_once() {
    let at = |y: f64| Point3 { x: 10.1, y, z: -2.0 };
    let arc = ArcTo { to: at(16.1), centre: Point2 { x: 10.1, y: 13.1 }, turn: Winding::CounterClockwise };
    let round = Helix::new(at(10.1), &arc).map(Course::Round).expect("half a turn");
    for radius in [2.8, 2.9, 2.95, 2.99] {
        let cutter = CutterSwept { radius: Length::mm(radius), bottom: Bottom::Flat };
        let mut left = block(0.5);
        let met = left.met(&Sweep3::new(round, cutter));
        assert_eq!(met, left.cut(&Sweep3::new(round, cutter)), "a cutter of the radius {radius}");
    }
}

/// A groove of a 6 mm cutter through the middle, 2 mm deep, 20 mm long: its area is 6 x 20 and the circle of its ends.
#[test]
fn a_groove_takes_off_the_area_the_cutter_covers() {
    let mut left = block(0.05);
    let at = |x: f64| Point3 { x, y: 17.0, z: -2.0 };
    let cutter = CutterSwept { radius: Length::mm(3.0), bottom: Bottom::Flat };
    let done = left.cut(&Sweep3::new(Course::Straight { from: at(5.0), to: at(25.0) }, cutter));
    let area = f64::from(done.lowered) * left.grid().cell().size().powi(2);
    let true_area = 6.0 * 20.0 + core::f64::consts::PI * 9.0;
    assert!((area - true_area).abs() < 0.005 * true_area, "{area} against {true_area}");
    assert!((done.deepest - 2.0).abs() < 1e-6, "{}", done.deepest);
}

/// A LONG SLANTED CUT TRIES A BAND ABOUT ITSELF, not its whole box: a 1 mm cutter from corner to corner of a block of
/// 120 000 cells lowers about 5000 of them.
#[test]
fn a_slanted_cut_tries_the_cells_about_it_and_not_its_whole_box() {
    let mut left = block(0.1);
    let from = Point3 { x: -5.0, y: 2.0, z: -1.0 };
    let cutter = CutterSwept { radius: Length::mm(0.5), bottom: Bottom::Flat };
    let course = Course::Straight { from, to: Point3 { x: 35.0, y: 32.0, z: -1.0 } };
    let before = work::done_here();
    let done = left.cut(&Sweep3::new(course, cutter));
    let tried = work::done_here().since(before).of(work::WorkKind::CellSwept);
    assert!(done.lowered > 4500, "{}", done.lowered);
    assert!(tried < 3 * u64::from(done.lowered), "{tried} cells tried to lower {}", done.lowered);
}

/// A RING TRIES THE CELLS OF ITS RING, not its whole box: half a turn of R 12 of a 1 mm cutter lowers about 3800 cells
/// of the 31 000 of its box.
#[test]
fn a_turn_tries_the_cells_of_its_ring_and_not_its_whole_box() {
    let mut left = block(0.1);
    let at = |x: f64| Point3 { x, y: 10.0, z: -1.0 };
    let arc = ArcTo { to: at(3.0), centre: Point2 { x: 15.0, y: 10.0 }, turn: Winding::CounterClockwise };
    let course = Course::Round(Helix::new(at(27.0), &arc).expect("a turn"));
    let cutter = CutterSwept { radius: Length::mm(0.5), bottom: Bottom::Flat };
    let before = work::done_here();
    let done = left.cut(&Sweep3::new(course, cutter));
    let tried = work::done_here().since(before).of(work::WorkKind::CellSwept);
    assert!(done.lowered > 3500, "{}", done.lowered);
    assert!(tried * 2 < 3 * u64::from(done.lowered), "{tried} cells tried to lower {}", done.lowered);
}

/// THE LAST COLUMN AND ROW hold what is left of the block: their middles stand in it, so a cutter that passes the block
/// by touches none of them.
#[test]
fn a_cutter_passing_the_block_by_lowers_no_cell_of_its_last_column() {
    let span = Span3 { min: Point3 { x: 0.0, y: 0.0, z: -5.0 }, max: Point3 { x: 10.2, y: 10.2, z: 0.0 } };
    let mut left = BlockLeft::whole(BlockAsk { span, cell: Length::mm(1.0) }).expect("a block");
    assert_eq!(left.grid().columns(), 11);
    let last = left.grid().middle_of(CellAt { column: 10, row: 10 });
    assert!(last.distance(Point2 { x: 10.1, y: 10.1 }) < 1e-9, "{last:?}");
    let at = |y: f64| Point3 { x: 11.25, y, z: -2.0 };
    let cutter = CutterSwept { radius: Length::mm(1.0), bottom: Bottom::Flat };
    let done = left.cut(&Sweep3::new(Course::Straight { from: at(-5.0), to: at(15.0) }, cutter));
    assert_eq!(done.lowered, 0);
}

#[test]
fn a_block_longer_than_its_grid_takes_longer_cells_and_one_of_no_size_is_refused() {
    let span = Span3 { min: Point3 { x: 0.0, y: 0.0, z: -10.0 }, max: Point3 { x: 4096.0, y: 10.0, z: 0.0 } };
    let left = BlockLeft::whole(BlockAsk { span, cell: Length::mm(0.1) }).expect("a long block");
    assert_eq!(left.grid().columns(), 2048);
    assert!((left.grid().cell().size() - 2.0).abs() < 1e-12);
    let far = left.grid().middle_of(CellAt { column: 2047, row: 0 });
    assert!(far.distance(Point2 { x: 4095.0, y: 1.0 }) < 1e-9, "{far:?}");
    let flat = Span3 { max: Point3 { z: -10.0, ..span.max }, ..span };
    assert_eq!(BlockLeft::whole(BlockAsk { span: flat, cell: Length::mm(1.0) }).err(), Some(BlockRefusal::NoBox));
    for cell in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let asked = BlockLeft::whole(BlockAsk { span, cell: Length::mm(cell) }).err();
        assert_eq!(asked, Some(BlockRefusal::NoCell), "{cell}");
    }
}

/// Gaps of air under the top of the block over a band of X, low to high.
#[derive(Clone, Debug)]
struct Hollow {
    /// Where the band begins along X.
    from: f64,
    /// Where it ends.
    to: f64,
    /// The gaps, low to high.
    gaps: Vec<Gap>,
}

/// A hollow somewhere in the block of [`block`]: its band 1 to 10 wide, one gap 0.5 to 3 high under the top, and a
/// second over it - apart by up to 2, or touching it.
fn hollow() -> impl Strategy<Value = Hollow> {
    let gap = |from: f64, high: f64| Gap::new(Reach { from, to: from + high });
    (-5.0..30.0, 1.0..10.0, -10.0..-7.0, 0.5..3.0, 0.0..2.0, 0.5..3.0).prop_filter_map(
        "gaps under the top",
        move |(from, wide, low, high, apart, upper)| {
            let first = gap(low, high)?;
            let second = gap(low + high + apart, upper).filter(|second| second.high() < 0.0);
            Some(Hollow { from, to: from + wide, gaps: std::iter::once(first).chain(second).collect() })
        },
    )
}

/// The block of [`block`] in cells of 0.5 with the hollow `hollow` under its top.
fn hollowed(hollow: &Hollow) -> BlockLeft {
    let column = |at: Point2| Column {
        top: Some(0.0),
        gaps: if (hollow.from..=hollow.to).contains(&at.x) { hollow.gaps.clone() } else { Vec::new() },
    };
    BlockLeft::columned(BlockAsk { span: BOX, cell: Length::mm(0.5) }, column).expect("a block")
}

/// The top of a column of material up to 0 with `gaps` under it, cut down to `level`: the highest of its material at
/// or under the level, and the gaps it keeps - those under that top.
fn cut_column(gaps: &[Gap], level: f64) -> Column {
    let mut top = level;
    for gap in gaps.iter().rev() {
        if f64::from(gap.low()) < top && top <= f64::from(gap.high()) {
            top = f64::from(gap.low());
        }
    }
    Column { top: Some(top), gaps: gaps.iter().copied().filter(|gap| f64::from(gap.high()) < top).collect() }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// A CUT THAT BREAKS INTO A HOLLOW FALLS TO ITS BOTTOM: every cell stands at the highest of its material at or
    /// under the lowest of the cuts over its middle - the bottom of a gap the cut broke into, and of one touching it
    /// under, a gap apart under it kept - in any order of the cuts.
    #[test]
    fn a_cut_that_breaks_into_a_hollow_falls_to_its_bottom_in_any_order(
        hollow in hollow(),
        cuts in proptest::collection::vec(cut(), 1..6),
    ) {
        let mut left = hollowed(&hollow);
        let mut turned = hollowed(&hollow);
        for one in &cuts {
            left.cut(one);
        }
        for one in cuts.iter().rev() {
            turned.cut(one);
        }
        for at in left.grid().cells() {
            let middle = left.grid().middle_of(at);
            let lowest = cuts.iter().filter_map(|one| one.lowest_over(middle)).fold(0.0, f64::min).max(-10.0);
            let in_band = (hollow.from..=hollow.to).contains(&middle.x);
            let wanted = if in_band { cut_column(&hollow.gaps, lowest) } else { cut_column(&[], lowest) };
            let held = f64::from(left.height(at).expect("a cell"));
            let top = wanted.top.unwrap_or(lowest);
            prop_assert!((held - top).abs() < 1e-5, "{at:?}: {held} against {top}");
            prop_assert_eq!(left.gaps(at), wanted.gaps.as_slice(), "{:?}", at);
            prop_assert_eq!(left.height(at), turned.height(at), "{:?} in the other order", at);
        }
    }
}

/// One layer of a tile, a cell after another: what it stands on, and up to where.
struct Slab {
    floors: Vec<f32>,
    tops: Vec<f32>,
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

    /// THE LAYERS OF A TILE HOLD ITS MATERIAL AND NOTHING OF ITS HOLLOWS: the block with a hollow, cut, laid in layers
    /// tile by tile - over every cell the layers stand one over another, apart, and hold together its height over the
    /// bottom less the gaps it keeps.
    #[test]
    fn the_layers_of_a_tile_hold_its_material_and_nothing_of_its_hollows(
        hollow in hollow(),
        cuts in proptest::collection::vec(cut(), 0..4),
    ) {
        let mut left = hollowed(&hollow);
        for one in &cuts {
            left.cut(one);
        }
        let bottom = f64::from(left.bottom());
        for (number, tile) in left.tiles().iter().enumerate() {
            let layers = match left.tile_material(number, tile.heights()) {
                TileMaterial::Whole => {
                    vec![Slab { floors: vec![left.bottom(); tile.heights().len()], tops: tile.heights().to_vec() }]
                }
                TileMaterial::Layered(layers) => layers
                    .iter()
                    .map(|layer| Slab { floors: layer.floors().to_vec(), tops: layer.tops().to_vec() })
                    .collect(),
            };
            for place in 0..tile.heights().len() {
                let at = left.grid().tile_cell(TilePlace { number, place });
                let Some(height) = left.height(at) else { continue };
                let gaps: f64 = left.gaps(at).iter().map(|gap| f64::from(gap.high()) - f64::from(gap.low())).sum();
                let wanted = (f64::from(height) - bottom - gaps).max(0.0);
                let mut held = 0.0;
                let mut under = bottom;
                for layer in &layers {
                    let floor = f64::from(layer.floors[place]);
                    let top = f64::from(layer.tops[place]);
                    if top > floor {
                        prop_assert!(floor >= under - 1e-6, "{:?}: a layer from {} under the one before", at, floor);
                        held += top - floor;
                        under = top;
                    }
                }
                prop_assert!((held - wanted).abs() < 1e-4, "{:?}: the layers hold {} of {}", at, held, wanted);
            }
        }
    }
}

/// A CUT THROUGH A HOLLOW TELLS THE MATERIAL IT TOOK, NOT THE AIR: the block over a gap from -8 to -2 across it, a
/// groove down to -5 cuts 2 of material - the 3 of the gap is air - and stands at -8.
#[test]
fn a_cut_through_a_hollow_tells_the_material_it_took_and_not_the_air() {
    let gap = Gap::new(Reach { from: -8.0, to: -2.0 }).expect("a gap");
    let left = &mut hollowed(&Hollow { from: -5.0, to: 35.0, gaps: vec![gap] });
    let at = |x: f64| Point3 { x, y: 17.0, z: -5.0 };
    let cutter = CutterSwept { radius: Length::mm(3.0), bottom: Bottom::Flat };
    let done = left.cut(&Sweep3::new(Course::Straight { from: at(5.0), to: at(25.0) }, cutter));
    assert!((done.deepest - 2.0).abs() < 1e-6, "the cut tells {} mm", done.deepest);
    let middle = left.grid().cell_under(Point2 { x: 15.0, y: 17.0 }).expect("a cell");
    assert_eq!(left.height(middle), Some(-8.0), "the cell does not fall to the bottom of the gap");
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// A RUN CUT TILE BY TILE IS THE RUN CUT MOVE BY MOVE: whatever the moves, on one thread and on four, each of them
    /// takes off or meets as much, by as many cells tried, and the block stands the same after each place asked for -
    /// the hollows of its cells with it.
    #[test]
    fn sweeps_taken_in_turn_leave_what_each_of_them_called_alone_leaves(
        hollow in hollow(),
        ways in proptest::collection::vec((cut(), any::<bool>()), 1..12),
        places in proptest::collection::btree_set(0_usize..12, 0..4),
    ) {
        let turns: Vec<SweepTurn<'_>> =
            ways.iter().map(|(one, cuts)| if *cuts { SweepTurn::Cuts(one) } else { SweepTurn::Weighed(one) }).collect();
        let kept: Vec<usize> = places.into_iter().filter(|place| *place < turns.len()).collect();
        let mut alone = hollowed(&hollow);
        let mut stood = Vec::new();
        let done: Vec<CutDone> = turns
            .iter()
            .enumerate()
            .map(|(place, turn)| {
                let done = match turn {
                    SweepTurn::Cuts(one) => alone.cut(one),
                    SweepTurn::Weighed(one) => alone.met(one),
                };
                if kept.contains(&place) {
                    stood.push(alone.clone());
                }
                done
            })
            .collect();
        stood.push(alone);
        let pool = ThreadPool::start(ThreadCount::new(4)).expect("a pool");
        let budget = pool.budget();
        for threads in [None, Some(&budget)] {
            let mut left = hollowed(&hollow);
            let taken = left.cut_in_turn(&turns, &kept, threads);
            prop_assert_eq!(&taken.done, &done);
            let after: Vec<BlockLeft> = taken.kept.into_iter().chain([left]).collect();
            prop_assert_eq!(after.len(), stood.len());
            for (got, wanted) in after.iter().zip(&stood) {
                prop_assert_eq!(heights(got), heights(wanted));
                for at in got.grid().cells() {
                    prop_assert_eq!(got.gaps(at), wanted.gaps(at), "{:?}", at);
                }
            }
        }
    }
}

/// What moves took off a block, the block after the places asked and at the end, and the work of it.
#[derive(PartialEq)]
struct TakenBy {
    done: Vec<CutDone>,
    kept: Vec<Vec<f32>>,
    work: work::WorkDone,
}

/// A pool of four threads.
fn four() -> ThreadPool {
    ThreadPool::start(ThreadCount::new(4)).expect("a pool")
}

/// `count` short moves of a ball in rows over the block, each on from the one before.
fn short_moves(count: u32) -> Vec<Sweep3> {
    let radius = Length::mm(3.0);
    let cutter = CutterSwept { radius, bottom: Bottom::Rounded { corner: radius } };
    let at = |step: u32| {
        let (row, along) = (f64::from(step / 400), f64::from(step % 400) * 0.1);
        Point3 { x: -5.0 + along, y: 2.0 + row * 0.2, z: -2.0 + (0.3 * along).sin() }
    };
    let way = |step: u32| Course::Straight { from: at(step), to: at(step + 1) };
    (0..count).map(|step| Sweep3::new(way(step), cutter)).collect()
}

#[test]
fn many_more_moves_than_a_thread_sorts_at_once_leave_the_block_as_on_one_thread() {
    let moves = short_moves(40_000);
    let turns: Vec<SweepTurn<'_>> = moves.iter().map(SweepTurn::Cuts).collect();
    let pool = four();
    let budget = pool.budget();
    let [alone, abreast] = [None, Some(&budget)].map(|threads| {
        let mut left = block(0.5);
        let taken = work::counted(|| left.cut_in_turn(&turns, &[17, 20_000], threads));
        let kept: Vec<Vec<f32>> = taken.answer.kept.iter().chain([&left]).map(heights).collect();
        TakenBy { done: taken.answer.done, kept, work: taken.work }
    });
    assert!(alone == abreast, "the threads change what the moves take off, or the work of it");
}

#[test]
fn most_cells_under_short_moves_of_a_ball_are_passed_over_without_reading_the_way() {
    let moves = short_moves(4_000);
    let mut left = block(0.5);
    let turns: Vec<SweepTurn<'_>> = moves.iter().map(SweepTurn::Cuts).collect();
    let done = work::counted(|| left.cut_in_turn(&turns, &[], None));
    let [swept, read] = [work::WorkKind::CellSwept, work::WorkKind::CellRead].map(|kind| done.work.of(kind));
    assert!(read > 0 && read * 3 < swept, "{read} cells read of {swept} swept");
}

#[test]
fn a_body_of_many_triangles_stands_on_the_grid_as_on_one_thread() {
    let at = |i: u32, j: u32| {
        let (x, y) = (-7.0 + 0.3 * f64::from(i), 0.0 + 0.25 * f64::from(j));
        Point3 { x, y, z: -5.0 + 3.0 * (0.5 * x).sin() * (0.4 * y).cos() }
    };
    let square = |i: u32, j: u32| {
        let (near, far) = (at(i, j), at(i + 1, j + 1));
        [Triangle3 { corners: [near, at(i + 1, j), far] }, Triangle3 { corners: [near, far, at(i, j + 1)] }]
    };
    let triangles: Vec<Triangle3> = (0..150).flat_map(|i| (0..140).flat_map(move |j| square(i, j))).collect();
    let pool = four();
    let left = block(0.25);
    let alone = left.standing(&triangles, None);
    assert!(heights(&alone).iter().any(|height| *height > -4.0), "GUARD: nothing stands");
    assert_eq!(heights(&alone), heights(&left.standing(&triangles, Some(&pool.budget()))));
}

#[test]
fn the_highest_under_a_long_loop_is_the_highest_under_any_of_its_moves() {
    let mut left = block(0.5);
    for one in short_moves(9_000).iter().step_by(7) {
        left.cut(one);
    }
    let pool = four();
    for skip in [0, 300, 2_000, 5_000] {
        let moves: Vec<Sweep3> = short_moves(9_000).split_off(skip);
        let highest = moves.iter().filter_map(|one| left.highest_under(std::slice::from_ref(one), None));
        let highest = highest.reduce(f64::max);
        assert!(highest.is_some(), "GUARD: the loop passes over the block");
        for threads in [None, Some(&pool.budget())] {
            assert_eq!(left.highest_under(&moves, threads), highest, "from the move {skip} on");
        }
    }
}
