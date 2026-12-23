//! A POCKET BY THE REST TAKES WHAT A BIGGER CUTTER LEFT AND NOTHING MORE: after a cutter of 12 mm one of 4 mm clears the
//! corners of a square and the neck between two chambers, by rings and adaptive, lifted between levels and staying
//! down; what both leave is what the small one alone would have left, no rapid meets material, and the small one feeds
//! a part of the way it would feed over the whole pocket. What the rest does not do is refused by name.

use qymcad_curve2::Contour;
use qymcad_curve2::arrange::Region;
use qymcad_math::{Length, Point2, Point3, Span3};
use qymcad_toolpath::{
    Between, BlockAsk, BlockLeft, Bottom, CellAt, ClearBy, CutterSwept, EndMill, FinishStock, FlatEndMillSize,
    InnerCorners, MoveKind, PocketJob, RestBar, RestPocket, RestRefusal, Stepover, Sweep3, Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// The side of a cell of the stock, mm.
const CELL: f64 = 0.25;
/// How far the two stocks may stand apart along the level, mm: the layer the rest passes over and the edge of a cell.
const APART: f64 = 2.0 * CELL;
/// How far apart they may stand in height, mm: the ridges left between two rings.
const RIDGE: f64 = 0.05;

fn never() -> bool {
    false
}

fn mill(diameter: f64) -> EndMill {
    EndMill::new(FlatEndMillSize { diameter: Length::mm(diameter), flutes: 2, flute_length: Length::mm(20.0) })
        .expect("a flat end mill")
}

/// Two chambers of 30 x 30 joined by a neck 20 long and 8 wide: a cutter of 12 mm gets into both, not into the neck.
fn two_chambers() -> Contour<usize> {
    let at = |x: f64, y: f64| Point2 { x, y };
    kit::polygon(&[
        at(-40.0, -15.0),
        at(-10.0, -15.0),
        at(-10.0, -4.0),
        at(10.0, -4.0),
        at(10.0, -15.0),
        at(40.0, -15.0),
        at(40.0, 15.0),
        at(10.0, 15.0),
        at(10.0, 4.0),
        at(-10.0, 4.0),
        at(-10.0, 15.0),
        at(-40.0, 15.0),
    ])
}

/// The block both shapes are cut into, its top at 0.
fn whole() -> BlockLeft {
    down_to(-10.0)
}

/// The same block with its bottom at `bottom`.
fn down_to(bottom: f64) -> BlockLeft {
    let span = Span3 { min: Point3 { x: -45.0, y: -20.0, z: bottom }, max: Point3 { x: 45.0, y: 20.0, z: 0.0 } };
    BlockLeft::whole(BlockAsk { span, cell: Length::mm(CELL) }).expect("a block")
}

/// The pocket of `regions` by a cutter of `diameter`, its rings half of it apart.
fn job(regions: &[Region<usize>], diameter: f64) -> PocketJob<'_, usize> {
    let stepover = Stepover::new(Length::mm(0.5 * diameter)).expect("a stepover");
    PocketJob { tool: mill(diameter), ..kit::pocket(regions, stepover) }
}

/// `stock` cut by every move of `path` with a cutter of `diameter`; no rapid may meet material.
fn cut_by(stock: &BlockLeft, path: &Toolpath, diameter: f64) -> BlockLeft {
    let cutter = |radius: f64| CutterSwept { radius: Length::mm(radius), bottom: Bottom::Flat };
    let mut left = stock.clone();
    for leg in path.legs() {
        let Some(course) = leg.course() else { continue };
        if leg.step.kind() == MoveKind::Rapid {
            // a wall brushes the cells it runs through: what a flight meets is read by a cutter a cell slimmer
            let met = left.met(&Sweep3::new(course, cutter(0.5 * diameter - CELL)));
            assert!(met.deepest <= RIDGE, "a rapid to {:?} meets {met:?}", leg.step.to());
        }
        left.cut(&Sweep3::new(course, cutter(0.5 * diameter)));
    }
    left
}

/// How long the cutter is fed along `path` in its cuts, mm.
fn cut_length(path: &Toolpath) -> f64 {
    let cuts = path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut);
    cuts.filter_map(|leg| leg.course()).map(qymcad_toolpath::Course::length).sum()
}

fn height(left: &BlockLeft, at: CellAt) -> f64 {
    f64::from(left.height(at).expect("a cell of the grid"))
}

/// A way of clearing.
#[derive(Clone, Copy, Debug)]
struct Way {
    clearing: ClearBy,
    between: Between,
}

const WAYS: [Way; 4] = [
    Way { clearing: ClearBy::Rings, between: Between::Lift },
    Way { clearing: ClearBy::Rings, between: Between::StayDown },
    Way { clearing: ClearBy::Adaptive, between: Between::Lift },
    Way { clearing: ClearBy::Adaptive, between: Between::StayDown },
];

#[test]
fn a_small_cutter_after_a_big_one_leaves_what_it_would_leave_alone_and_feeds_a_part_of_the_way() {
    for (name, outer) in [("square 30", kit::square(30.0)), ("two chambers", two_chambers())] {
        let regions = [Region { outer, holes: Vec::new() }];
        let big = cut_by(&whole(), &job(&regions, 12.0).toolpath().expect("the big cutter"), 12.0);
        for way in WAYS {
            let small = PocketJob { clearing: way.clearing, between: way.between, ..job(&regions, 4.0) };
            let alone = small.toolpath().expect("the small cutter alone");
            let rest = RestPocket { pocket: small, stock: &big, ignored: Length::mm(CELL) };
            let laid = rest.toolpath(&never).unwrap_or_else(|why| panic!("{name}, {way:?}: {why:?}"));
            assert_eq!(laid.unreached, 0, "{name}, {way:?}");
            let (fed, whole_way) = (cut_length(&laid.path), cut_length(&alone));
            assert!(fed > 1.0 && fed < 0.6 * whole_way, "{name}, {way:?}: {fed} mm fed of {whole_way}");

            let wanted = cut_by(&whole(), &alone, 4.0);
            let (least, most) = (wanted.drawn_in(Length::mm(APART)), wanted.drawn_out(Length::mm(APART)));
            let got = cut_by(&big, &laid.path, 4.0);
            for at in got.grid().cells() {
                let (stands, place) = (height(&got, at), got.grid().middle_of(at));
                assert!(stands >= height(&least, at) - RIDGE, "{name}, {way:?}: cut to {stands} at {place:?}");
                assert!(stands <= height(&most, at) + RIDGE, "{name}, {way:?}: left at {stands} at {place:?}");
            }
        }
    }
}

#[test]
fn nothing_left_and_what_is_not_got_into_are_told_apart() {
    let square = [Region { outer: kit::square(30.0), holes: Vec::new() }];
    let once = job(&square, 6.0);
    let cleared = cut_by(&whole(), &once.toolpath().expect("a pocket"), 6.0);
    let again = RestPocket { pocket: once, stock: &cleared, ignored: Length::mm(CELL) };
    assert_eq!(again.toolpath(&never).err(), Some(RestRefusal::NothingLeft));
    // 6.5 mm wide: the centre of the cutter has a place of 0.5 mm to turn in
    let tight = [Region { outer: kit::square(6.5), holes: Vec::new() }];
    let narrow = RestPocket { pocket: job(&tight, 6.0), stock: &whole(), ignored: Length::mm(CELL) };
    let diameter = Length::mm(6.0);
    assert_eq!(narrow.toolpath(&never).err(), Some(RestRefusal::NotReached { diameter, rooms: 1 }));
}

/// A POCKET CUT THROUGH THE BLOCK LEAVES NOTHING UNDER ITS FLOOR: the pocket 7 mm deep through a block of 5 and of 6.5
/// mm, so its last level or two stand under the bottom. The same cutter again finds nothing, a smaller one the corners
/// alone.
#[test]
fn a_pocket_through_the_block_finds_nothing_left_under_its_bottom() {
    let square = [Region { outer: kit::square(30.0), holes: Vec::new() }];
    for bottom in [-5.0, -6.5] {
        let block = down_to(bottom);
        let big = job(&square, 12.0);
        let cleared = cut_by(&block, &big.toolpath().expect("a pocket"), 12.0);
        let again = RestPocket { pocket: big, stock: &cleared, ignored: Length::mm(CELL) };
        assert_eq!(again.toolpath(&never).err(), Some(RestRefusal::NothingLeft), "a block down to {bottom}");
        let small = job(&square, 4.0);
        let rest = RestPocket { pocket: small, stock: &cleared, ignored: Length::mm(CELL) };
        let fed = cut_length(&rest.toolpath(&never).expect("the corners").path);
        let whole_way = cut_length(&small.toolpath().expect("the small cutter alone"));
        assert!(fed < 0.4 * whole_way, "a block down to {bottom}: {fed} mm fed of {whole_way}");
    }
}

/// POCKETS FAR APART ARE CUT THE NEAREST FIRST: from one end of a row to the other, not to and fro, whatever the order
/// they are given in.
#[test]
fn pockets_far_apart_are_cut_from_one_to_the_nearest() {
    let at = |x: f64| {
        let map = qymcad_curve2::Map2::shift(qymcad_math::Vec2 { x, y: 0.0 });
        Region { outer: kit::square(8.0), holes: Vec::new() }.transformed(map)
    };
    let regions = [-30.0, 10.0, -10.0, 30.0].map(at);
    let rest = RestPocket { pocket: job(&regions, 4.0), stock: &whole(), ignored: Length::mm(CELL) };
    let path = rest.toolpath(&never).expect("a path").path;
    let mut places: Vec<f64> = Vec::new();
    for leg in path.legs().filter(|leg| leg.step.kind() != MoveKind::Rapid) {
        let place = 20.0 * ((leg.step.to().x - 10.0) / 20.0).round() + 10.0;
        if places.last().is_none_or(|last| (last - place).abs() > 1.0) {
            places.push(place);
        }
    }
    let across: f64 = places.windows(2).map(|pair| (pair[1] - pair[0]).abs()).sum();
    assert!(across < 61.0, "{across} mm from pocket to pocket: {places:?}");
}

/// A NARROW PLACE IS TOLD ONCE, at however many levels the cutter does not get into it.
#[test]
fn a_place_too_narrow_at_every_level_is_counted_once() {
    let tight = Region { outer: kit::square(6.5), holes: Vec::new() };
    let map = qymcad_curve2::Map2::shift(qymcad_math::Vec2 { x: 25.0, y: 0.0 });
    let regions = [Region { outer: kit::square(20.0), holes: Vec::new() }, tight.transformed(map)];
    let pocket = job(&regions, 6.0);
    let levels = pocket.heights.depth().mm / pocket.step_down.length().mm;
    assert!(levels > 1.0, "GUARD: the pocket is cut at {levels} levels");
    let laid = RestPocket { pocket, stock: &whole(), ignored: Length::mm(CELL) }.toolpath(&never).expect("a path");
    assert_eq!(laid.unreached, 1);
}

#[test]
fn what_the_rest_does_not_do_is_refused_by_name_and_a_stop_is_heard() {
    let regions = [Region { outer: kit::square(30.0), holes: Vec::new() }];
    let stock = whole();
    let plain = job(&regions, 4.0);
    let finish = Some(FinishStock::new(Length::mm(0.2)).expect("a finish"));
    let leads = kit::every_lead().pop().expect("a lead").leads;
    let cases = [
        (PocketJob { finish, ..plain }, RestBar::Finish),
        (PocketJob { leads, ..plain }, RestBar::Leads),
        (PocketJob { corners: InnerCorners::Relieved, ..plain }, RestBar::Relief),
    ];
    for (pocket, what) in cases {
        let refused = RestPocket { pocket, stock: &stock, ignored: Length::mm(CELL) }.toolpath(&never).err();
        assert_eq!(refused, Some(RestRefusal::Bars { what }));
    }
    let stopped = RestPocket { pocket: plain, stock: &stock, ignored: Length::mm(CELL) }.toolpath(&|| true).err();
    assert_eq!(stopped, Some(RestRefusal::Stopped));
}

#[test]
fn a_body_drawn_out_stands_at_the_highest_of_the_cells_about() {
    let step = |at: Point2| Some(if at.x > 0.0 { -2.0 } else { -8.0 });
    let span = Span3 { min: Point3 { x: -5.0, y: -5.0, z: -10.0 }, max: Point3 { x: 5.0, y: 5.0, z: 0.0 } };
    let body = BlockLeft::topped(BlockAsk { span, cell: Length::mm(CELL) }, step).expect("a body");
    for by in [0.0, 0.1, 0.25, 1.0, 3.0] {
        let (outer, inner) = (body.drawn_out(Length::mm(by)), body.drawn_in(Length::mm(by)));
        for at in body.grid().cells() {
            let x = body.grid().middle_of(at).x;
            let here = height(&body, at);
            assert!(height(&outer, at) >= here && here >= height(&inner, at), "{by}: at {x}");
            // the wall at 0 goes out by `by` at least and by two cells more at most
            if (-by..0.0).contains(&x) {
                assert!((height(&outer, at) + 2.0).abs() < 1e-6, "{by}: at {x} the wall is not drawn out");
            } else if x < -by - 2.0 * CELL {
                assert!((height(&outer, at) + 8.0).abs() < 1e-6, "{by}: at {x} the wall is drawn too far");
            }
        }
    }
}
