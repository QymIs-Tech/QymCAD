//! WHERE THE STOCK LIES ON THE TABLE: moved and turned as asked, from either side - the stock, the zero and the table
//! stand one to another as the numbers say while the parts stay in the world; a round part turned takes no more stock;
//! the paths run in the axes of the machine; and parts are brought in beside each other on one table.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, SetUp, bring_of, brought, places, set_up, span};
use proptest::prelude::*;
use qymcad_cam::{
    BoxPoint, CamOp, CamRefusal, CamSection, ImportAsk, Margins, MarginsAsked, OperationInput, OperationParts,
    PartExtent, PartSource, RecordOp, ReimportAsk, RemoveAsk, Setup, SetupAsk, SetupLaid, SetupSide, ShapeSource,
    Stock, TablePlace, ZeroAt, apply, check, operation_path, read_section, write_section,
};
use qymcad_curve2::Segment2;
use qymcad_math::{Angle, Length, Point2, Point3, Span3, Unit3, Vec3, hull, tol};
use qymcad_toolpath::RunKind;

/// How near two points computed by a turn and back are one, mm.
const NEAR: f64 = 1e-6;

/// The corners of the box of a part of `size` at `corner`.
fn boxes() -> impl Strategy<Value = Span3> {
    let corner = (-300.0_f64..300.0, -300.0_f64..300.0, -50.0_f64..50.0);
    let size = (1.0_f64..200.0, 1.0_f64..200.0, 1.0_f64..60.0);
    (corner, size).prop_map(|((x, y, z), (dx, dy, dz))| span(Point3 { x, y, z }, Vec3 { x: dx, y: dy, z: dz }))
}

/// The setup `setup` of `section`, measured.
fn laid(section: &CamSection, setup: &Setup) -> SetupLaid {
    section.measured(setup).expect("measured")
}

proptest! {
    #[test]
    fn the_stock_lies_on_the_table_where_asked_and_holds_the_parts_at_any_turn_from_either_side(
        part in boxes(),
        x in -900.0_f64..900.0,
        y in -900.0_f64..900.0,
        turn in -360.0_f64..360.0,
        side in prop_oneof![Just(SetupSide::Top), Just(SetupSide::Bottom)],
        zero in prop::sample::select(BoxPoint::all().map(ZeroAt::Stock).collect::<Vec<ZeroAt>>()),
        margin in 0.0_f64..20.0,
    ) {
        let Brought { section, parts } = brought(&[part]);
        let margins = Margins::new(MarginsAsked {
            side: Length::mm(margin),
            top: Length::mm(1.0),
            bottom: Length::mm(0.0),
        })
        .expect("margins");
        let plain = Setup { stock: Stock::AroundParts(margins), zero, side, ..Setup::of(parts) };
        let place = TablePlace { x: Length::mm(x), y: Length::mm(y), turn: Angle::degrees(turn) };
        let asked = laid(&section, &Setup { place, ..plain.clone() });

        // the block on the table: its middle where asked, its bottom on the table
        let on = asked.on_table();
        let middle = on.centre();
        prop_assert!((middle.x - x).abs() < NEAR && (middle.y - y).abs() < NEAR && on.min.z.abs() < NEAR, "{on:?}");
        // the table in the world holds the block there: a corner of the one is the corner of the other
        let corner = asked.table().point(on.min);
        prop_assert!(corner.distance(asked.frame.point(asked.block.min)) < NEAR);
        // the spindle comes from the side asked, the axes of the table are those of the machine
        let up = asked.table().rotation.apply_unit(Unit3::Z).get().z;
        let wanted = if side == SetupSide::Top { 1.0 } else { -1.0 };
        prop_assert!((up - wanted).abs() < tol::SAME_WAY, "the spindle comes from {up}");

        // every corner of the part is in the block, margins away at the nearest
        let seen: Vec<Point3> = part.corners().iter().map(|at| asked.in_setup(*at)).collect();
        let low = |along: fn(&Point3) -> f64| seen.iter().map(along).fold(f64::INFINITY, f64::min);
        let high = |along: fn(&Point3) -> f64| seen.iter().map(along).fold(f64::NEG_INFINITY, f64::max);
        prop_assert!((low(|p| p.x) - margin - asked.block.min.x).abs() < NEAR);
        prop_assert!((low(|p| p.y) - margin - asked.block.min.y).abs() < NEAR);
        prop_assert!((asked.block.max.x - high(|p| p.x) - margin).abs() < NEAR);
        prop_assert!((asked.block.max.y - high(|p| p.y) - margin).abs() < NEAR);

        // turned by `turn`, what lay along X of the machine lies that far round from it
        let before = laid(&section, &plain);
        let edge = |at: &SetupLaid| at.frame.rotation.inverse().apply_unit(Unit3::X).get();
        let (was, now) = (edge(&before), edge(&asked));
        let radians = turn.to_radians();
        let wanted = Vec3 {
            x: was.x * radians.cos() - was.y * radians.sin(),
            y: was.x * radians.sin() + was.y * radians.cos(),
            z: was.z,
        };
        prop_assert!((now - wanted).length() < NEAR, "turned by {turn}: {now:?}, not {wanted:?}");
    }

    #[test]
    fn parts_brought_in_one_after_another_stand_on_one_table_and_never_one_in_another(
        extents in prop::collection::vec(boxes(), 1..5),
    ) {
        let Brought { section, parts } = brought(&extents);
        let span_of = |id| match section.part(id).expect("a part").extent {
            PartExtent::Measured(span) => span,
            PartExtent::Unmeasured => panic!("a part brought in is measured"),
        };
        let spans: Vec<Span3> = parts.iter().map(|id| span_of(*id)).collect();
        prop_assert_eq!(spans[0], extents[0], "the first part is moved");
        for (at, (span, was)) in spans.iter().zip(&extents).enumerate() {
            prop_assert!((span.min.z - extents[0].min.z).abs() < NEAR, "the part {at} hangs off the table");
            prop_assert!((span.max - span.min - (was.max - was.min)).length() < NEAR, "the part {at} changed size");
            for other in &spans[..at] {
                let apart = (other.min.x - span.max.x)
                    .max(span.min.x - other.max.x)
                    .max(other.min.y - span.max.y)
                    .max(span.min.y - other.max.y);
                prop_assert!(apart >= -NEAR, "the part {at} stands in another: {span:?}, {other:?}");
            }
        }
        let text = write_section(&section).expect("written");
        prop_assert_eq!(read_section(&text), Ok(section.clone()), "the places are not read back");
    }
}

/// A PART BROUGHT IN IS LAID BESIDE THE PARTS SEEN ONLY: over every set of the parts before it left out of the view,
/// it overlaps none of those seen, and with every one left out it lies where it stands in the CAD, as the first part
/// does. Reported behaviour: with the parts and the setup before hidden, a new part still came in aside of them.
#[test]
fn a_part_brought_in_is_laid_beside_the_parts_seen_and_with_none_seen_where_it_stands() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit, unit]);
    let source = section.part(parts[0]).expect("the first").source;
    let ShapeSource::Body(body) = source.shape else { panic!("a part of a body") };
    let other_body = qymcad_doc::BodyRef { slot: qymcad_doc::BodySlot { index: 1 }, ..body };
    let fresh = PartSource { shape: ShapeSource::Body(other_body), ..source };
    for unseen in [Vec::new(), vec![parts[0]], vec![parts[1]], parts.clone()] {
        let ask = CamOp::Import(ImportAsk { bodies: vec![bring_of(fresh, unit)], unseen: unseen.clone() });
        let applied = apply(&section, &ask).expect("in");
        let new = applied.section.parts().find(|entry| !parts.contains(&entry.id)).expect("the new part");
        let PartExtent::Measured(now) = new.part.extent else { panic!("not measured") };
        for seen in parts.iter().filter(|part| !unseen.contains(part)) {
            let PartExtent::Measured(other) = section.part(*seen).expect("seen").extent else { panic!("not measured") };
            assert!(now.gap_from_above(other) >= -tol::SAME_POINT.mm, "left out {unseen:?}: it lies in {seen:?}");
        }
        // the part beside the first left out, its place is taken: laid no farther than it lay
        if unseen == [parts[1]] {
            let was = section.part(parts[1]).expect("the second").laid_by;
            assert!(
                (new.part.laid_by - was).length() < 1e-6,
                "the place let free is not taken: {:?}",
                new.part.laid_by
            );
        }
        if unseen.len() == parts.len() {
            assert_eq!(new.part.laid_by, Vec3::ZERO, "every part left out, it is laid aside still");
        }
    }
}

#[test]
fn a_round_part_turned_takes_no_more_stock_and_one_of_no_outline_takes_the_box_of_its_box() {
    let disc = span(Point3 { x: -20.0, y: -20.0, z: 0.0 }, Vec3 { x: 40.0, y: 40.0, z: 5.0 });
    let round = hull((0..720_u32).map(|step| {
        let at = f64::from(step).to_radians() / 2.0;
        Point2 { x: 20.0 * at.cos(), y: 20.0 * at.sin() }
    }));
    let at = brought(&[disc]);
    let source = at.section.part(at.parts[0]).expect("the part").source;
    let wide = |outline: Vec<Point2>| {
        let bodies = vec![qymcad_cam::Bring { outline, ..bring_of(source, disc) }];
        let section = apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies, unseen: Vec::new() }))
            .expect("in")
            .section;
        let part = section.parts().next().expect("a part").id;
        let place = TablePlace { turn: Angle::degrees(45.0), ..TablePlace::default() };
        let block = laid(&section, &Setup { stock: none_over(), place, ..Setup::of(vec![part]) }).block;
        block.max.x - block.min.x
    };
    let round = wide(round);
    assert!((round - 40.0).abs() < 0.01, "a disc of 40 turned takes {round}");
    let boxed = wide(Vec::new());
    assert!((boxed - 40.0 * std::f64::consts::SQRT_2).abs() < 0.01, "the corners of its box take {boxed}");
}

/// A stock of no margin.
fn none_over() -> Stock {
    Stock::AroundParts(
        Margins::new(MarginsAsked { side: Length::mm(0.0), top: Length::mm(0.0), bottom: Length::mm(0.0) })
            .expect("margins"),
    )
}

#[test]
fn a_contour_of_a_part_turned_on_the_table_stays_on_the_part() {
    let held = set_up(1);
    let draft = held.contour(0);
    let setup = held.section.setup(held.setups[0]).expect("the setup").clone();
    let cuts = |place| {
        let laid = laid(&held.section, &Setup { place, ..setup.clone() });
        let parts = OperationParts::of(&held.section, &draft.kind);
        let input = OperationInput {
            kind: &draft.kind,
            tool: &draft.tool,
            setup: laid,
            parts: &parts,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
            found: qymcad_cam::StockFound::AsSetup,
        };
        places(&operation_path(input, &|| false).expect("a path"), RunKind::Cut)
    };
    let middle = cuts(TablePlace::default());
    let place = TablePlace { x: Length::mm(100.0), y: Length::mm(-40.0), turn: Angle::degrees(90.0) };
    let turned = cuts(place);
    // over the part in the world the cutter runs along the same lines: every place of the one run stands on the other.
    // It may begin at the middle of another side - the longest side lowest on the table, every side of a square as long
    // - so the places of the two runs are not the same, and the last side runs back to the first place
    for off in [Aside { run: &turned, other: &middle }.farthest(), Aside { run: &middle, other: &turned }.farthest()] {
        assert!(off < 0.1, "the turned part is cut {off} aside");
    }
}

/// The places of a run beside another closed run.
struct Aside<'a> {
    run: &'a [Point3],
    other: &'a [Point3],
}

impl Aside<'_> {
    /// How far the place of the run farthest from the sides of the other stands from them, mm.
    fn farthest(&self) -> f64 {
        let off = |at: &Point3| {
            let next = self.other.iter().cycle().skip(1);
            let sides = self.other.iter().zip(next).map(|(from, to)| {
                let nearest = Segment2 { from: from.flat(), to: to.flat() }.distance(at.flat());
                // the runs lie flat, each at its level
                nearest.max((from.z - at.z).abs())
            });
            sides.fold(f64::INFINITY, f64::min)
        };
        self.run.iter().map(off).fold(0.0, f64::max)
    }
}

#[test]
fn a_place_out_of_reach_is_refused_and_one_kept_is_read_back() {
    let SetUp { section, parts, .. } = set_up(1);
    let add = |place| {
        CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup { place, ..Setup::of(parts.clone()) }))))
    };
    let middle = TablePlace::default();
    let far = Length::mm(TablePlace::MOST.mm + 1.0);
    let none = Length::mm(f64::NAN);
    for place in [
        TablePlace { x: far, ..middle },
        TablePlace { y: Length::mm(-far.mm), ..middle },
        TablePlace { x: none, ..middle },
        TablePlace { turn: Angle::degrees(f64::INFINITY), ..middle },
    ] {
        assert_eq!(check(&section, &add(place)), Some(CamRefusal::PlaceOutOfRange), "{place:?}");
    }
    let kept = TablePlace { x: Length::mm(12.5), y: Length::mm(-3.0), turn: Angle::degrees(30.0) };
    let made = apply(&section, &add(kept)).expect("a setup").section;
    let text = write_section(&made).expect("written");
    assert_eq!(read_section(&text), Ok(made.clone()));
    assert!(made.setups().any(|entry| entry.setup.place == kept), "the place is not kept");
    assert!(!String::from_utf8_lossy(&write_section(&section).expect("written")).contains("place:"), "a place unsaid");
}

#[test]
fn a_part_brought_in_again_stays_where_it_was_laid_and_a_place_let_free_is_taken() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit, unit]);
    let entry = section.part(parts[1]).expect("the second").clone();
    assert!(entry.laid_by.x >= 10.0, "a second part over the first is not laid beside it: {:?}", entry.laid_by);
    assert!((entry.placed.shift - entry.laid_by).length() < NEAR, "its copy does not stand where it is laid");
    // the body has grown and stands lower in the CAD: laid as far aside as before, on the table still
    let grown = span(Point3 { x: 0.0, y: 0.0, z: -4.0 }, Vec3 { x: 30.0, y: 10.0, z: 20.0 });
    let copy = qymcad_cam::CopyHeld::Taken(std::sync::Arc::from(vec![2u8]));
    let body = qymcad_cam::Bring { recipe: qymcad_math::Bits128::of(2), copy, ..bring_of(entry.source, grown) };
    let again = apply(&section, &CamOp::Reimport(ReimportAsk { part: parts[1], body })).expect("again").section;
    let part = again.part(parts[1]).expect("the second");
    let PartExtent::Measured(now) = part.extent else { panic!("measured") };
    assert!((now.min.x - entry.laid_by.x).abs() < NEAR && now.min.z.abs() < NEAR, "laid elsewhere: {now:?}");
    // the first one grown into the second is laid beside it, and one grown down alone keeps its bottom on the table
    let wide = span(Point3 { x: 0.0, y: 0.0, z: -4.0 }, Vec3 { x: 60.0, y: 10.0, z: 20.0 });
    let first = section.part(parts[0]).expect("the first").source;
    let copy = qymcad_cam::CopyHeld::Taken(std::sync::Arc::from(vec![3u8]));
    let body = qymcad_cam::Bring { recipe: qymcad_math::Bits128::of(3), copy, ..bring_of(first, wide) };
    let both = apply(&section, &CamOp::Reimport(ReimportAsk { part: parts[0], body })).expect("again").section;
    let reach = |id| match both.part(id).map(|part| part.extent) {
        Some(PartExtent::Measured(span)) => span,
        other => panic!("not measured: {other:?}"),
    };
    let (one, two) = (reach(parts[0]), reach(parts[1]));
    assert!(one.min.x > two.max.x || two.min.x > one.max.x, "one stands in the other: {one:?}, {two:?}");
    assert!(one.min.z.abs() < NEAR, "grown down it hangs through the table: {one:?}");
    // the first part gone, a part over its place stands there
    let left = apply(&section, &CamOp::Remove(RemoveAsk { part: parts[0] })).expect("taken out").section;
    let source = section.part(parts[0]).expect("the first").source;
    let back = apply(&left, &CamOp::Import(ImportAsk { bodies: vec![bring_of(source, unit)], unseen: Vec::new() }))
        .expect("back")
        .section;
    let last = back.parts().last().expect("a part").part.clone();
    assert!(last.laid_by.length() < NEAR, "its own place is free, yet it is laid aside: {:?}", last.laid_by);
}
