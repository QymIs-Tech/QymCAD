//! THE FLAT AREAS OF A PART CUT IN A SETUP, over generated levels and steps: each area is cut down to its own level and
//! no lower, the highest first, in as many levels as its step asks or in one where the last pass alone is asked; an
//! area at the top of the stock is left out, and one the cutter does not get over is passed over and counted.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{SetUp, chain, flat, path_asked, places, set_up};
use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamRefusal, CamTool, CurveRun, CurvesTaken, FlatPasses, FlatTaken, FlatsRecord, OperationDraft,
    OperationInput, OperationKind, OperationParts, RecordOp, SetupSide, apply, flats_unreached,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_math::{Frame3, Length, Point2, Point3, tol};
use qymcad_toolpath::{Coolant, RunKind};

/// Where a square of 20 mm of the part lies.
#[derive(Clone, Copy, Debug)]
struct Lies {
    /// How far along X it starts, mm.
    x: f64,
    /// Its level in the part, mm.
    z: f64,
}

/// The square at `lies` as a flat area with nothing over it.
fn area(held: &SetUp, lies: Lies) -> FlatTaken {
    let plane = Frame3 { origin: Point3 { x: lies.x, y: 0.0, z: lies.z }, ..Frame3::WORLD };
    flat(CurvesTaken { plane, ..chain(held.parts[0], 4) })
}

/// The flat areas `areas` cut a millimetre a level.
fn flats(areas: Vec<FlatTaken>) -> FlatsRecord {
    FlatsRecord { step_down: Length::mm(1.0), ..FlatsRecord::of(areas, &CamTool::fresh_end_mill()) }
}

/// The places the cutter cuts at along the flat areas `record` from above, in the frame of the part.
fn cuts(held: &SetUp, record: &FlatsRecord) -> Vec<Point3> {
    cuts_from(held, SetupSide::Top, record)
}

/// The places it cuts at from `side` of the part.
fn cuts_from(held: &SetUp, side: SetupSide, record: &FlatsRecord) -> Vec<Point3> {
    let kind = OperationKind::Flats(record.clone());
    places(&path_asked(held, side, &kind).expect("a path"), RunKind::Cut)
}

/// The levels among `cuts`, each once, in the order cut.
fn levels(cuts: &[Point3]) -> Vec<f64> {
    let mut seen: Vec<f64> = Vec::new();
    for p in cuts {
        if seen.iter().all(|z| (z - p.z).abs() > tol::WELD.mm) {
            seen.push(p.z);
        }
    }
    seen
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn each_area_is_cut_to_its_own_level_the_highest_first(
        deep in 0.5..5.0f64,
        below in 0.5..4.5f64,
        from in prop_oneof![Just(SetupSide::Top), Just(SetupSide::Bottom)],
    ) {
        let held = set_up(1);
        // how deep a level stands under the side cut from, as the spindle sees it; the part is 10 mm high
        let depth = |z: f64| if from == SetupSide::Top { 10.0 - z } else { z };
        let near = Lies { x: 0.0, z: depth(deep) };
        let far = Lies { x: 60.0, z: depth(deep + below) };
        let record = flats(vec![area(&held, near), area(&held, far)]);
        let all = cuts_from(&held, from, &record);
        let (first, second) = all.split_at(all.iter().position(|p| p.x >= 40.0).expect("the lower area is cut"));
        prop_assert!(second.iter().all(|p| p.x >= 40.0), "the areas are cut by turns");
        for (cut, lies) in [(first, near), (second, far)] {
            let deepest = cut.iter().map(|p| depth(p.z)).fold(f64::NEG_INFINITY, f64::max);
            prop_assert!((deepest - depth(lies.z)).abs() <= tol::WELD.mm, "{lies:?} is cut {deepest} deep");
        }
        let last = levels(&cuts_from(&held, from, &FlatsRecord { passes: FlatPasses::Last, ..record }));
        prop_assert_eq!(last.len(), 2, "the last pass alone runs at {:?}", &last);
        let wanted = [near.z, far.z];
        prop_assert!(last.iter().zip(wanted).all(|(z, level)| (z - level).abs() <= tol::WELD.mm), "{:?}", last);
    }
}

/// The loops over an area may stray from the walls they are read off: the cutter keeps that much farther off them, as
/// by so much stock.
#[test]
fn the_cutter_keeps_farther_off_loops_that_stray() {
    let held = set_up(1);
    let low = area(&held, Lies { x: 0.0, z: 4.0 });
    let floor = FlatTaken { over: walls_round(&low), ..low };
    let record = flats(vec![floor]);
    let cut = |stock: f64, strays: f64| {
        let record = FlatsRecord { stock_to_leave: Length::mm(stock), strays: Length::mm(strays), ..record.clone() };
        cuts(&held, &record)
    };
    assert_eq!(cut(0.1, 0.2), cut(0.3, 0.0), "what the loops stray is not kept off");
    assert_ne!(cut(0.1, 0.2), cut(0.1, 0.0), "GUARD: what is kept off changes nothing");
}

#[test]
fn a_record_of_no_area_or_of_loops_that_cannot_be_is_refused() {
    let held = set_up(1);
    let low = area(&held, Lies { x: 0.0, z: 4.0 });
    let round = low.curves.runs[0].clone();
    let open = CurveRun { curves: round.curves[..3].to_vec() };
    let crossing = mapped(&round, |p| Point2 { x: p.x + 10.0, y: p.y + 10.0 });
    let with = |over: Vec<CurveRun>| flats(vec![FlatTaken { over, ..low.clone() }]);
    let taken = |record: FlatsRecord| {
        let (setup, tool) = (held.setups[0], CamTool::fresh_end_mill());
        let kind = OperationKind::Flats(record);
        let draft = OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: qymcad_cam::OpCopies::One,
            setup,
            name: None,
            coolant: Coolant::Off,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
            tool,
            kind,
        };
        apply(&held.section, &CamOp::Record(RecordOp::AddOperation(Box::new(draft)))).is_ok()
    };
    assert!(taken(with(walls_round(&low))), "GUARD: walls round an area are taken");
    assert!(!taken(flats(Vec::new())), "no area is taken");
    assert!(!taken(with(vec![open])), "an open loop is taken");
    assert!(!taken(with(vec![round, crossing])), "loops that cross are taken");
    let stock_to_leave = Length::mm(0.5);
    for strays in [-0.5, f64::NAN] {
        let record = FlatsRecord { stock_to_leave, strays: Length::mm(strays), ..with(Vec::new()) };
        assert!(!taken(record), "loops straying by {strays} are taken");
    }
}

#[test]
fn an_area_at_the_top_of_the_stock_is_left_out_and_one_too_narrow_is_counted() {
    let held = set_up(1);
    let setup = held.section.setup(held.setups[0]).expect("the setup");
    let laid = held.section.measured(setup).expect("measured");
    let top = common::stock_of(laid).max.z;
    let on_top = area(&held, Lies { x: 0.0, z: top });
    let alone = OperationKind::Flats(flats(vec![on_top.clone()]));
    let refused = path_asked(&held, SetupSide::Top, &alone);
    assert!(matches!(refused, Err(CamRefusal::Value { .. })), "nothing to take off is not told: {refused:?}");

    let low = area(&held, Lies { x: 0.0, z: 4.0 });
    let both = cuts(&held, &flats(vec![on_top, low.clone()]));
    assert_eq!(both, cuts(&held, &flats(vec![low.clone()])), "the area at the top is cut");

    // the same square the floor of a recess of its size, the cutter wider than it
    let walled = FlatTaken { over: walls_round(&low), ..low.clone() };
    let record = flats(vec![low, walled]);
    let wide = CamTool::fresh_end_mill().with_diameter(Length::mm(25.0));
    let record = FlatsRecord { stepover: Length::mm(5.0), ..record };
    let kind = OperationKind::Flats(record);
    let parts = OperationParts::of(&held.section, &kind);
    let input = OperationInput {
        kind: &kind,
        tool: &wide,
        setup: laid,
        parts: &parts,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        found: qymcad_cam::StockFound::AsSetup,
    };
    assert_eq!(flats_unreached(input), Ok(1), "the recess narrower than the cutter is not counted");
}

/// The walls round the floor `recess`: its own outline and one 10 mm outside it.
fn walls_round(recess: &FlatTaken) -> Vec<CurveRun> {
    let own = recess.curves.runs[0].clone();
    let out = mapped(&own, |p| Point2 { x: p.x * 2.0 - 10.0, y: p.y * 2.0 - 10.0 });
    vec![own, out]
}

/// The straight sides of `run` with every end moved by `to`.
fn mapped(run: &CurveRun, to: impl Fn(Point2) -> Point2) -> CurveRun {
    let line = |side: &Curve| Curve::Line(Segment2 { from: to(side.at(0.0)), to: to(side.at(1.0)) });
    CurveRun { curves: run.curves.iter().map(line).collect() }
}
