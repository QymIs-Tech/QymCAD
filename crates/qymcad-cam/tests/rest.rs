//! A CUT BY THE REST IN THE PLAN OF A SETUP: a part of 20 x 20 x 10 in a stock 2 mm wider a side and 1 mm higher, its
//! top cleared by a mill of 6 mm and then by one of 3 mm that takes only what the first left. The rest follows the
//! order of the plan, is worked out from the same stock a run ends with, lays every copy against that one stock, says
//! why it cannot be cut, and is kept by a field an older file does not have.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use std::cell::Cell;
use std::sync::Arc;

use common::bench::{Bench, bench, under_stock};
use common::solid::heights_solid;
use common::{chain, rates, set_up, without_fields};
use proptest::prelude::{ProptestConfig, prop, prop_assert, proptest};
use qymcad_cam::{
    CamRefusal, CamTool, Compared, CurveRun, CurvesFrom, CurvesTaken, CutsWhat, HeightAt, HeightFrom, LeaveAsk,
    OpCopies, OperationDraft, OperationId, OperationKind, PartCopyId, PartMesh, PartsCompared, PocketRecord, RecordOp,
    SetupSide, SimOperation, Simulation, SketchSource, StockStart, SurfaceRecord, SurfaceWay, left_after, read_section,
    write_section,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{IdAlloc, PatternNumbers, RowNumbers};
use qymcad_math::{Length, Point2, Point3, Vec2};
use qymcad_mesh::{Built, Mesh};
use qymcad_toolpath::{Between, BlockLeft, RestRefusal};

impl Bench {
    /// The top of the part cleared 4 mm under the top of the stock by a mill of `diameter`.
    fn pocket(&self, row: u64, diameter: f64, cuts: CutsWhat) -> SimOperation {
        let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(diameter));
        self.operation(row, mill.clone(), OperationKind::Pocket(self.pocketed(&mill, cuts)))
    }

    fn pocketed(&self, mill: &CamTool, cuts: CutsWhat) -> PocketRecord {
        let mut record = PocketRecord::of(vec![chain(self.part, 4)], mill);
        record.heights.bottom = under_stock(-4.0);
        record.cuts = cuts;
        record
    }

    /// The part with a pit in it roughed by a flat mill of `diameter`.
    fn roughed(&self, row: u64, diameter: f64, cuts: CutsWhat) -> SimOperation {
        let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(diameter));
        let mut record = SurfaceRecord::of(vec![self.part], SurfaceWay::rough(&mill));
        record.heights.bottom = SurfaceRecord::bottom_under(Length::mm(10.0));
        if let SurfaceWay::Rough(way) = &mut record.way {
            way.cuts = cuts;
        }
        let mut operation = self.operation(row, mill, OperationKind::Surface(record));
        let built = Arc::new(Built::new(pitted(), Vec::new(), Vec::new()).expect("a body"));
        operation.parts = operation.parts.meshed(vec![PartMesh { part: self.part, built, strays: Length::mm(0.0) }]);
        operation
    }
}

/// How long the operation `row` of `run` takes, seconds; none for one left out.
fn takes(run: &Simulation, row: u64) -> Option<f64> {
    let id = OperationId::of_raw(row);
    run.runs().iter().find(|one| one.operation == id).map(|one| one.clocked.total())
}

/// Why the operation `row` of `run` was left out.
fn refused(run: &Simulation, row: u64) -> Option<CamRefusal> {
    let id = OperationId::of_raw(row);
    run.left_out().iter().find(|one| one.operation == id).map(|one| one.refusal)
}

#[test]
fn a_smaller_mill_by_the_rest_clears_the_corners_a_bigger_one_left_in_a_part_of_the_time() {
    let bench = bench(SetupSide::Top);
    let run_of = |cuts| bench.run(&[bench.pocket(1, 6.0, CutsWhat::Whole), bench.pocket(2, 3.0, cuts)]);
    let (whole, rest) = (run_of(CutsWhat::Whole), run_of(CutsWhat::Rest));
    assert!(rest.left_out().is_empty(), "{:?}", rest.left_out());
    let (long, short) = (takes(&whole, 2).expect("the whole"), takes(&rest, 2).expect("the rest"));
    assert!(short < 0.5 * long, "the rest takes {short} s, the whole pocket {long} s");
    let end = rest.stock_at(rest.total(), None);
    let after_first = rest.stock_at(takes(&rest, 1).expect("the first"), None);
    // 3.25 mm from the centre of the big mill in the corner, past its 3 mm; 1.13 mm from the small one, within its 1.5
    let corner = Point2 { x: 0.7, y: 0.7 };
    assert!(bench.under_top(after_first.left(), corner).abs() < 1e-3, "GUARD: the big mill leaves the corner");
    let cut = bench.under_top(end.left(), corner);
    assert!((cut + 4.0).abs() < 1e-3, "the corner stands at {cut}");
}

/// THE REST IS OF WHAT STANDS ABOVE IT IN THE PLAN: first in it, or with the operation before it left out of the work,
/// it finds the stock whole and clears all of the pocket.
#[test]
fn a_rest_first_in_the_plan_clears_the_whole_pocket() {
    let bench = bench(SetupSide::Top);
    let (big, small) = (bench.pocket(1, 6.0, CutsWhat::Whole), bench.pocket(2, 3.0, CutsWhat::Rest));
    let after = takes(&bench.run(&[big.clone(), small.clone()]), 2).expect("after");
    for (name, plan) in [("before it", vec![small.clone(), big]), ("alone", vec![small])] {
        let first = takes(&bench.run(&plan), 2).expect("first");
        assert!(first > 2.0 * after, "{name}: {first} s, after the big mill {after} s");
    }
}

#[test]
fn a_rest_that_cannot_be_cut_says_why_and_nothing_left_does_not_stop_the_rest_after_it() {
    let bench = bench(SetupSide::Top);
    // 40 mm goes into no part of a square of 20
    let uncut = [bench.pocket(1, 40.0, CutsWhat::Whole), bench.pocket(2, 3.0, CutsWhat::Rest)];
    let operation = OperationId::of_raw(1);
    assert_eq!(refused(&bench.run(&uncut), 2), Some(CamRefusal::RestAfterUncut { operation }));

    let again = [
        bench.pocket(1, 6.0, CutsWhat::Whole),
        bench.pocket(2, 6.0, CutsWhat::Rest),
        bench.pocket(3, 3.0, CutsWhat::Rest),
    ];
    let run = bench.run(&again);
    assert_eq!(refused(&run, 2), Some(CamRefusal::Rest { rest: RestRefusal::NothingLeft }));
    assert_eq!(refused(&run, 3), None, "one with nothing to cut leaves the stock known");

    let fine = [bench.pocket(1, 6.0, CutsWhat::Whole), bench.pocket(2, 0.15, CutsWhat::Rest)];
    let coarse = refused(&bench.run(&fine), 2);
    assert!(matches!(coarse, Some(CamRefusal::RestCoarse { .. })), "{coarse:?}");
}

/// EVERY COPY FINDS WHAT IS LEFT AT IT: a copy beside the stock finds nothing, one shifted by 2 mm finds a strip the
/// big mill did not cut; one path moved to the copies would cut at both what is left at the first.
#[test]
fn the_copies_of_a_rest_are_each_cut_by_what_is_left_at_them() {
    let bench = bench(SetupSide::Top);
    let shifted = |by: f64| {
        let first = RowNumbers { count: 2, step: Vec2 { x: by, y: 0.0 } };
        let mut rest = bench.pocket(2, 3.0, CutsWhat::Rest);
        rest.asked.copies = OpCopies::Laid(PatternNumbers::Linear { first, second: None });
        rest
    };
    let run = |rest: SimOperation| {
        let run = bench.run(&[bench.pocket(1, 6.0, CutsWhat::Whole), rest]);
        takes(&run, 2).expect("the rest is cut")
    };
    let one = run(bench.pocket(2, 3.0, CutsWhat::Rest));
    let off = run(shifted(40.0));
    let on = run(shifted(2.0));
    assert!((off - one).abs() < 0.1 * one, "a copy off the stock takes time: {off} s, {one} s of one");
    assert!(on > one, "the strip under the second copy is not cut: {on} s, {one} s of one");
}

/// COPIES THAT OVERLAP ARE CUT IN THEIR TURN AT EVERY LEVEL: what one takes the next is planned without, so none goes
/// through material it takes for air.
#[test]
fn copies_that_overlap_meet_no_material_they_take_for_air() {
    let bench = bench(SetupSide::Top);
    for by in [2.0, 5.0, 11.0] {
        for between in [Between::Lift, Between::StayDown] {
            let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(4.0));
            let mut record = bench.pocketed(&mill, CutsWhat::Rest);
            record.step_down = Length::mm(1.0);
            record.between = between;
            let mut rest = bench.operation(1, mill, OperationKind::Pocket(record));
            let first = RowNumbers { count: 2, step: Vec2 { x: by, y: 0.0 } };
            rest.asked.copies = OpCopies::Laid(PatternNumbers::Linear { first, second: None });
            let run = bench.run(&[rest]);
            assert!(run.left_out().is_empty(), "{by}: {:?}", run.left_out());
            assert!(run.events().is_empty(), "{by}, {between:?}: {:?}", run.events());
            let end = run.stock_at(run.total(), None);
            for x in [5.0, 10.0, 15.0] {
                let cut = bench.under_top(end.left(), Point2 { x, y: 10.0 });
                assert!((cut + 4.0).abs() < 1e-3, "{by}: at {x} the floor stands at {cut}");
            }
        }
    }
}

/// A LAYER LEFT ON THE WALLS IS CUT BY THE REST, however thin beside the cutter: 0.3 mm on the walls of a pocket under
/// a mill of 12 mm.
#[test]
fn a_thin_layer_left_on_the_walls_is_taken_by_the_rest() {
    let bench = bench(SetupSide::Top);
    let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(12.0));
    for leave in [0.2, 0.3, 0.45, 1.0] {
        let mut first = bench.pocketed(&mill, CutsWhat::Whole);
        first.stock_to_leave = Length::mm(leave);
        let first = bench.operation(1, mill.clone(), OperationKind::Pocket(first));
        let run = bench.run(&[first, bench.pocket(2, 12.0, CutsWhat::Rest)]);
        assert_eq!(refused(&run, 2), None, "{leave} left");
        let on_wall = Point2 { x: 0.5 * leave, y: 10.0 };
        let after_first = run.stock_at(takes(&run, 1).expect("the first"), None);
        assert!(bench.under_top(after_first.left(), on_wall).abs() < 1e-3, "GUARD: {leave} is left on the wall");
        let cut = bench.under_top(run.stock_at(run.total(), None).left(), on_wall);
        assert!((cut + 4.0).abs() < 1e-3, "{leave} left on the wall stands at {cut}");
    }
}

/// A box to clear on the bench, its near side 1 mm in along Y.
struct Boxed {
    x: f64,
    wide: f64,
    long: f64,
}

/// A POCKET OF UNLIKE BOTTOMS BY THE REST: what is left of either taking is cut, one with nothing left is passed by,
/// and the rooms the cutter does not get into are counted over them all.
#[test]
fn a_rest_of_two_bottoms_cuts_what_is_left_of_either_and_counts_the_rooms_of_both() {
    let bench = bench(SetupSide::Top);
    let boxed = |Boxed { x, wide, long }: Boxed| {
        let mut taken = chain(bench.part, 4);
        let at = |x: f64, y: f64| Point2 { x, y };
        let c = [at(x, 1.0), at(x + wide, 1.0), at(x + wide, 1.0 + long), at(x, 1.0 + long)];
        let sides = (0..4).map(|k| Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] }));
        taken.runs = vec![CurveRun { curves: sides.collect() }];
        taken
    };
    // over the foot of the part the chains lie at: 3 and 5 mm into its 10
    let over = |boxes: Vec<CurvesTaken>, diameter: f64, cuts| {
        let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(diameter));
        let mut record = PocketRecord::of(boxes, &mill);
        record.heights.bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(7.0) };
        record.bottoms = [7.0, 5.0].map(Length::mm)[..record.curves.len()].to_vec();
        record.cuts = cuts;
        bench.operation(if cuts == CutsWhat::Rest { 2 } else { 1 }, mill, OperationKind::Pocket(record))
    };
    let wide = || [1.0, 11.0].map(|x| boxed(Boxed { x, wide: 8.0, long: 18.0 })).to_vec();
    let run = bench.run(&[over(wide(), 6.0, CutsWhat::Whole), over(wide(), 3.0, CutsWhat::Rest)]);
    assert!(run.left_out().is_empty(), "{:?}", run.left_out());
    let end = run.stock_at(run.total(), None);
    for (corner, down) in [(Point2 { x: 1.7, y: 1.7 }, 4.0), (Point2 { x: 11.7, y: 1.7 }, 6.0)] {
        let cut = bench.under_top(end.left(), corner);
        assert!((cut + down).abs() < 1e-3, "the corner at {corner:?} stands at {cut}, not {down} down");
    }
    // the first cleared whole by the mill that comes again: its corners stay out of reach, the second is cut
    let first = over(vec![boxed(Boxed { x: 1.0, wide: 8.0, long: 18.0 })], 6.0, CutsWhat::Whole);
    let run = bench.run(&[first, over(wide(), 6.0, CutsWhat::Rest)]);
    assert_eq!(refused(&run, 2), None, "one with nothing left stops the other");
    let middle = bench.under_top(run.stock_at(run.total(), None).left(), Point2 { x: 15.0, y: 10.0 });
    assert!((middle + 6.0).abs() < 1e-3, "the other stands at {middle}");
    // neither has a place for the cutter to go down in
    let tight = [1.0, 11.0].map(|x| boxed(Boxed { x, wide: 6.5, long: 6.5 })).to_vec();
    let told = refused(&bench.run(&[over(tight, 6.0, CutsWhat::Rest)]), 2);
    assert!(matches!(told, Some(CamRefusal::Rest { rest: RestRefusal::NotReached { rooms: 2, .. } })), "{told:?}");
}

/// THE REST LEFT BY A SETUP BEFORE IS THE REST AS WELL: the corners cut in a setup that starts from what the one before
/// it left take as long as in one setup after the big mill.
#[test]
fn a_rest_first_in_a_setup_cuts_what_the_setup_before_left() {
    let bench = bench(SetupSide::Top);
    let left = |operations: &[SimOperation], start: StockStart<'_>| {
        let ask = LeaveAsk { setup: bench.setup, operations, start, rates: rates(), threads: None, stopped: &|| false };
        left_after(ask).expect("the stock left")
    };
    let (big, small) = (bench.pocket(1, 6.0, CutsWhat::Whole), bench.pocket(2, 3.0, CutsWhat::Rest));
    let before = left(std::slice::from_ref(&big), StockStart::OfSetup);
    let apart = left(std::slice::from_ref(&small), StockStart::Rest(before.rest()));
    let together = left(&[big, small], StockStart::OfSetup);
    let (apart, together) = (apart.rest().left, together.rest().left);
    for at in together.grid().cells() {
        assert_eq!(apart.height(at), together.height(at), "{at:?}");
    }
}

/// THE REST OF A POCKET CUT THROUGH THE STOCK IS ITS CORNERS: the bottom half a millimetre under the stock, the way a
/// window is cut, and the same mill again has nothing to cut.
#[test]
fn a_rest_through_the_stock_does_not_cut_its_floor_again() {
    let bench = bench(SetupSide::Top);
    let through = |row: u64, diameter: f64, cuts: CutsWhat| {
        let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(diameter));
        let mut record = bench.pocketed(&mill, cuts);
        record.heights.bottom = under_stock(-(bench.setup.block.max.z - bench.setup.block.min.z) - 0.5);
        bench.operation(row, mill, OperationKind::Pocket(record))
    };
    let run = |row: SimOperation| bench.run(&[through(1, 6.0, CutsWhat::Whole), row]);
    let same = run(through(2, 6.0, CutsWhat::Rest));
    assert_eq!(refused(&same, 2), Some(CamRefusal::Rest { rest: RestRefusal::NothingLeft }));
    let rest = takes(&run(through(2, 3.0, CutsWhat::Rest)), 2).expect("the corners");
    let whole = takes(&run(through(2, 3.0, CutsWhat::Whole)), 2).expect("the whole");
    assert!(rest < 0.5 * whole, "the rest takes {rest} s, the whole {whole} s");
}

/// The part 20 x 20 x 10 with a pit 4 mm deep in its middle, its sides sloping.
fn pitted() -> Mesh {
    let inside = |place: usize| (1..5).contains(&place);
    let heights: Vec<f64> =
        (0..36).map(|place| if inside(place % 6) && inside(place / 6) { 6.0 } else { 10.0 }).collect();
    heights_solid(&heights)
}

/// A ROUGHING BY THE REST CLEARS WHAT A BIGGER MILL LEFT OF THE PIT, quicker than the whole over again, goes no deeper
/// than the part, and cuts at every copy what is left at that copy: one beside the stock adds nothing.
#[test]
fn a_roughing_by_the_rest_clears_what_the_big_mill_left_and_no_more() {
    let bench = bench(SetupSide::Top);
    let run_of = |rest: SimOperation| {
        let run = bench.run(&[bench.roughed(1, 10.0, CutsWhat::Whole), rest]);
        assert!(run.left_out().is_empty(), "{:?}", run.left_out());
        run
    };
    let whole = run_of(bench.roughed(2, 3.0, CutsWhat::Whole));
    let rest = run_of(bench.roughed(2, 3.0, CutsWhat::Rest));
    let (long, short) = (takes(&whole, 2).expect("the whole"), takes(&rest, 2).expect("the rest"));
    assert!(short < 0.6 * long, "the rest takes {short} s, the whole {long} s");
    let first = rest.stock_at(takes(&rest, 1).expect("the first"), None);
    let (end, wanted) = (rest.stock_at(rest.total(), None), whole.stock_at(whole.total(), None));
    // the corner of the floor of the pit, where the mill of 10 mm does not get
    let corner = Point2 { x: 6.5, y: 6.5 };
    let (was, now) = (bench.under_top(first.left(), corner), bench.under_top(end.left(), corner));
    assert!(now < was - 1.0, "the corner of the pit stands at {now}, at {was} after the big mill");
    let least = wanted.left().drawn_in(Length::mm(0.2));
    let most = wanted.left().drawn_out(Length::mm(0.2));
    for at in end.left().grid().cells() {
        let height = |of: &BlockLeft| f64::from(of.height(at).expect("a cell"));
        assert!(height(end.left()) >= height(&least) - 0.05, "{at:?}: cut deeper than the whole roughing cuts");
        assert!(height(end.left()) <= height(&most) + 0.4, "{at:?}: more is left than by the whole roughing");
    }

    let copied = |count: usize, by: f64| {
        let mut copied = bench.roughed(2, 3.0, CutsWhat::Rest);
        let first = RowNumbers { count, step: Vec2 { x: by, y: 0.0 } };
        copied.asked.copies = OpCopies::Laid(PatternNumbers::Linear { first, second: None });
        run_of(copied)
    };
    // 1500 copies past the stock are not laid at all
    for count in [2, 1500] {
        let took = takes(&copied(count, 60.0), 2).expect("the rest at its places");
        assert!((took - short).abs() < 0.1 * short, "{count} copies off the stock take {took} s, {short} s of one");
    }
    let near = copied(2, 2.0);
    assert!(near.events().is_empty(), "a copy 2 mm aside: {:?}", near.events());
}

/// A STOCK WORKED OUT IS GIVEN UP WHEREVER IT STANDS once nobody wants it.
#[test]
fn a_stock_wanted_no_more_is_given_up_in_the_middle() {
    let bench = bench(SetupSide::Top);
    let operations = [bench.pocket(1, 6.0, CutsWhat::Whole), bench.pocket(2, 3.0, CutsWhat::Rest)];
    let asked_until = |most: u32| {
        let asked = Cell::new(0_u32);
        let stopped = || {
            asked.set(asked.get() + 1);
            asked.get() > most
        };
        let start = StockStart::OfSetup;
        let ask = LeaveAsk {
            setup: bench.setup,
            operations: &operations,
            start,
            rates: rates(),
            threads: None,
            stopped: &stopped,
        };
        let done = left_after(ask).err();
        assert!(asked.get() <= most.saturating_add(1), "asked again after it was told to stop");
        LeftUntil { refused: done, asked: asked.get() }
    };
    let whole = asked_until(u32::MAX);
    assert_eq!(whole.refused, None, "a stock nobody gives up");
    for most in [0, 1, whole.asked / 2, whole.asked - 1] {
        assert_eq!(asked_until(most).refused, Some(CamRefusal::Stopped), "given up after {most} of {}", whole.asked);
    }
}

/// What came of a stock given up after so many questions.
struct LeftUntil {
    /// Why it gave nothing, if it did not come to its end.
    refused: Option<CamRefusal>,
    /// How many times it asked whether it is still wanted.
    asked: u32,
}

/// THE CORNERS LEFT OF A POCKET DRAWN IN A SKETCH ARE MATERIAL LEFT: the pocket is asked of the part as it is drawn,
/// not as its round mill leaves it, and its floor is within the tolerance.
#[test]
fn the_corners_a_mill_leaves_of_a_drawn_pocket_are_told_left() {
    let bench = bench(SetupSide::Top);
    let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(6.0));
    let mut record = bench.pocketed(&mill, CutsWhat::Whole);
    sketched(&mut record);
    let run = bench.run_on(&bench.shape([10.0; 16]), &[bench.operation(1, mill, OperationKind::Pocket(record))]);
    assert!(run.left_out().is_empty() && run.events().is_empty(), "{:?}, {:?}", run.left_out(), run.events());
    let end = run.stock_at(run.total(), None);
    let parts = PartsCompared::of(run.asked().expect("the parts"), Length::mm(0.1), &|| false).expect("compared");
    let told = |x: f64, y: f64| {
        let seen = bench.setup.in_setup(Point3 { x, y, z: 5.0 }).flat();
        parts.at(end.left(), end.left().grid().cell_under(seen).expect("a cell"))
    };
    assert_eq!(told(0.4, 0.4), Some(Compared::Left), "a corner left");
    assert_eq!(told(10.0, 10.0), Some(Compared::Within), "the floor");
}

/// A PLACE SPOILT BEFORE STAYS SPOILT UNDER A POCKET DRAWN OVER IT, in both ways the stock is coloured: the pocket of a
/// face goes 3 mm into the part, then one drawn in a sketch 4 mm.
#[test]
fn a_place_spoilt_before_a_drawn_pocket_is_told_cut_into() {
    let bench = bench(SetupSide::Top);
    let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(6.0));
    let mut spoils = bench.pocketed(&mill, CutsWhat::Whole);
    spoils.heights.bottom = under_stock(-3.0);
    let mut drawn = bench.pocketed(&mill, CutsWhat::Whole);
    sketched(&mut drawn);
    let kinds = [spoils, drawn].map(OperationKind::Pocket);
    let operations: Vec<SimOperation> =
        (1..).zip(kinds).map(|(row, kind)| bench.operation(row, mill.clone(), kind)).collect();
    let run = bench.run_on(&bench.shape([10.0; 16]), &operations);
    let end = run.stock_at(run.total(), None);
    let middle = bench.setup.in_setup(Point3 { x: 10.0, y: 10.0, z: 5.0 }).flat();
    let at = end.left().grid().cell_under(middle).expect("a cell");
    assert!(run.gouged(end.left(), at), "GUARD: the place is not told spoilt in the colours of the material");
    let parts = PartsCompared::of(run.asked().expect("the parts"), Length::mm(0.1), &|| false).expect("compared");
    assert_eq!(parts.at(end.left(), at), Some(Compared::Gouged));
}

/// The curves of `pocket` as a sketch draws them.
fn sketched(pocket: &mut PocketRecord) {
    let drawn = pocket.curves.first_mut().expect("the curves of the pocket");
    let print = qymcad_cam::runs_print(drawn.plane, &drawn.runs);
    let sketch = IdAlloc::past(1, None).fresh();
    drawn.from = CurvesFrom::Sketch(SketchSource { sketch, picks: Vec::new(), print });
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 12, ..ProptestConfig::default() })]

    /// THE STOCK A REST IS WORKED OUT FROM IS THE ONE THE RUN ENDS WITH, for any plan of walls and pockets by any
    /// mills.
    #[test]
    fn the_stock_left_by_a_plan_is_the_stock_its_run_ends_with(
        plan in prop::collection::vec((0..3u8, 3.0..8.0f64), 0..5),
    ) {
        let bench = bench(SetupSide::Top);
        let operations: Vec<SimOperation> = (1..).zip(&plan).map(|(row, (kind, diameter))| match kind {
            0 => bench.wall(row),
            1 => bench.pocket(row, *diameter, CutsWhat::Whole),
            _ => bench.pocket(row, *diameter, CutsWhat::Rest),
        }).collect();
        let run = bench.run(&operations);
        let end = run.stock_at(run.total(), None);
        let left = left_after(LeaveAsk {
            threads: None,
            setup: bench.setup,
            operations: &operations,
            start: StockStart::OfSetup,
            rates: rates(),
            stopped: &|| false,
        }).expect("the stock left");
        let left = left.rest().left;
        for at in left.grid().cells() {
            let (one, other) = (left.height(at), end.left().height(at));
            prop_assert!(
                one.zip(other).is_some_and(|(one, other)| (one - other).abs() < 1e-4),
                "{at:?}: {one:?} left, {other:?} at the end of the run"
            );
        }
    }
}

/// THE CHOICE IS KEPT, AND AN OLDER FILE READS AS A CUT OF ALL: the version of the section stays, all of it is written
/// as before the choice was there, and the rest reads back as it was written.
#[test]
fn what_is_cut_is_kept_and_a_file_without_it_cuts_all() {
    let mill = CamTool::fresh_end_mill();
    let kinds: [fn(PartCopyId, &CamTool, CutsWhat) -> OperationKind; 2] = [
        |part, mill, cuts| OperationKind::Pocket(PocketRecord { cuts, ..PocketRecord::of(vec![chain(part, 4)], mill) }),
        |part, mill, cuts| {
            let mut record = SurfaceRecord::of(vec![part], SurfaceWay::rough(mill));
            if let SurfaceWay::Rough(way) = &mut record.way {
                way.cuts = cuts;
            }
            OperationKind::Surface(record)
        },
    ];
    for kind in kinds {
        let mut texts = Vec::new();
        for cuts in [CutsWhat::Whole, CutsWhat::Rest] {
            let mut held = set_up(1);
            let kind = kind(held.parts[0], &mill, cuts);
            let draft = OperationDraft { tool: mill.clone(), kind, ..held.contour(0) };
            held.add_row(RecordOp::AddOperation(Box::new(draft)));
            let bytes = write_section(&held.section).expect("written");
            assert_eq!(read_section(&bytes).expect("read"), held.section, "{cuts:?}");
            texts.push(String::from_utf8(bytes).expect("text"));
        }
        assert!(!texts[0].contains("cuts:"), "all of it is written as a field");
        assert!(texts[1].contains("cuts:"), "the rest is not written");
        assert_eq!(without_fields(&texts[1], &["cuts"]), texts[0], "the rest changes more than its field");
    }
}
