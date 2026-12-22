//! THE ROUND BAR OF A SETUP, measured by the outline of the parts and not by their box: a round part is cut from any
//! bar it goes in, standing or lying any way on the table; a square one from none thinner than its diagonal; the top
//! of a standing bar is as far over the parts as asked and the rest of its length under them; a bar a file kept before
//! the outline was measured is the bar it was.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, bring_of, brought, span};
use qymcad_cam::{
    BarAxis, BarEnds, BarOwn, BarSizes, Bring, CamOp, CamRefusal, CamSection, ImportAsk, Lay, LayAsk, Made, Margins,
    MarginsAsked, OwnOutlines, PartCopyId, RoundBar, Setup, SetupLaid, Stock, StockFault, TablePlace, apply,
    read_section, write_section,
};
use qymcad_math::{Angle, Frame3, Length, Point2, Point3, Rotation3, Unit3, Vec2, Vec3, hull};

/// The boss of the probes: 14 mm across, 10 mm high.
const ACROSS: f64 = 14.0;
/// Its height, mm.
const HIGH: f64 = 10.0;
/// How far a size may be off by the rounding of the turns, mm.
const NEAR: f64 = 1e-6;

/// What the part is, seen along its own Z.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// Round.
    Boss,
    /// Square, as wide.
    Square,
}

/// The points of the part in its own frame.
fn points(shape: Shape) -> Vec<Point3> {
    let middle = Point2 { x: ACROSS / 2.0, y: ACROSS / 2.0 };
    let ring: Vec<Point2> = match shape {
        Shape::Boss => (0..180_u32)
            .map(|step| middle + Vec2::at_heading(Angle::degrees(f64::from(step) * 2.0)) * (ACROSS / 2.0))
            .collect(),
        Shape::Square => {
            [[0.0, 0.0], [ACROSS, 0.0], [ACROSS, ACROSS], [0.0, ACROSS]].map(|[x, y]| Point2 { x, y }).to_vec()
        }
    };
    [0.0, HIGH].into_iter().flat_map(|z| ring.iter().map(move |at| Point3 { x: at.x, y: at.y, z })).collect()
}

/// The part alone on the table and laid there.
struct OnTable {
    section: CamSection,
    part: PartCopyId,
}

/// The part of `shape` brought in, tipped by `tip` and turned by `turn`.
fn on_table(shape: Shape, tip: Rotation3, turn: Angle) -> OnTable {
    let points = points(shape);
    let extent = span(Point3::ORIGIN, Vec3 { x: ACROSS, y: ACROSS, z: HIGH });
    let Brought { section, parts } = brought(&[extent]);
    let source = section.part(parts[0]).expect("the part").source;
    let seen = |plane: Frame3| hull(points.iter().map(|at| plane.project(*at)));
    let bring = Bring { outline: seen(Frame3::WORLD), sides: OwnOutlines::of(seen), ..bring_of(source, extent) };
    let import = CamOp::Import(ImportAsk { bodies: vec![bring], unseen: Vec::new() });
    let applied = apply(&CamSection::default(), &import).expect("brought in");
    let Made::Parts(parts) = applied.made else { panic!("a part brought in") };
    let lay = Lay { by: Vec3::ZERO, turn, tip };
    let laid = apply(&applied.section, &CamOp::Lay(LayAsk { part: parts[0], lay, drawn: points })).expect("laid");
    // what is measured is what a file keeps
    let section = read_section(&write_section(&laid.section).expect("written")).expect("read");
    OnTable { section, part: parts[0] }
}

/// The setup of the part cut from `bar`, the setup turned back by the `turn` the part lies at: along its axes.
fn cut_from(table: &OnTable, bar: RoundBar, turn: Angle) -> Result<SetupLaid, CamRefusal> {
    let back = Angle::radians(-turn.to_radians());
    let place = TablePlace { turn: back, ..TablePlace::default() };
    table.section.measured(&Setup { stock: Stock::Bar(bar), place, ..Setup::of(vec![table.part]) })
}

/// A bar of its own `diameter` along `axis`, 40 mm long, standing 1 mm over the part.
fn own(axis: BarAxis, diameter: f64) -> RoundBar {
    let ends = if axis == BarAxis::Z { BarEnds::TopOver(Length::mm(1.0)) } else { BarEnds::Middled };
    let own = BarOwn { diameter: Length::mm(diameter), length: Length::mm(40.0), ends };
    RoundBar::new(axis, BarSizes::Own(own)).expect("a bar")
}

/// One way the part lies and the axis of the bar round its own axis.
struct Way {
    axis: BarAxis,
    tip: Rotation3,
    turn: Angle,
}

/// The part standing, lying along X and along Y, and lying at 30 deg on the table with its setup turned back as far.
fn ways() -> [Way; 4] {
    let quarter = Angle::degrees(90.0);
    [
        Way { axis: BarAxis::Z, tip: Rotation3::IDENTITY, turn: Angle::ZERO },
        Way { axis: BarAxis::X, tip: Rotation3::about(Unit3::Y, quarter), turn: Angle::ZERO },
        Way { axis: BarAxis::Y, tip: Rotation3::about(Unit3::X, quarter), turn: Angle::ZERO },
        Way { axis: BarAxis::X, tip: Rotation3::about(Unit3::Y, quarter), turn: Angle::degrees(30.0) },
    ]
}

/// Reported behaviour: a boss of 14 mm took no bar thinner than 20 mm, as the bar was measured round its box.
#[test]
fn a_round_part_is_cut_from_a_bar_as_thin_as_it_is_and_a_square_one_from_none_under_its_diagonal() {
    let refused = Err(CamRefusal::Stock { fault: StockFault::BarUnderParts });
    for Way { axis, tip, turn } in ways() {
        for (shape, least) in [Shape::Boss, Shape::Square].into_iter().zip([ACROSS, ACROSS * 2.0_f64.sqrt()]) {
            let table = on_table(shape, tip, turn);
            let laid = cut_from(&table, own(axis, least + 0.2), turn);
            let laid = laid.unwrap_or_else(|why| panic!("{shape:?} along {axis:?} takes no bar 0.2 over it: {why:?}"));
            let plane = axis.across();
            let across = plane.project(laid.block.max) - plane.project(laid.block.min);
            assert!((across.x - least - 0.2).abs() < NEAR && (across.y - least - 0.2).abs() < NEAR, "{:?}", laid.block);
            assert_eq!(cut_from(&table, own(axis, least - 0.2), turn), refused, "{shape:?} along {axis:?}");
        }
    }
}

/// THE BAR GROWN BY THE FIRST MARGINS is 2 mm past the outline across: 18 mm round the boss, not 23.8 mm round its box.
#[test]
fn a_bar_no_size_is_typed_of_is_grown_from_the_outline() {
    let grown = |axis| RoundBar::new(axis, BarSizes::Grown(Margins::DEFAULT)).expect("a bar");
    for Way { axis, tip, turn } in ways() {
        let laid = cut_from(&on_table(Shape::Boss, tip, turn), grown(axis), turn).expect("a bar round the boss");
        let plane = axis.across();
        let across = plane.project(laid.block.max) - plane.project(laid.block.min);
        assert!((across.x - 18.0).abs() < NEAR, "{axis:?}: {across:?}");
    }
}

/// THE TOP OF A STANDING BAR is as far over the parts as asked, whatever its length; one that ends inside them is
/// refused, and so is a top asked of a bar lying down.
#[test]
fn a_standing_bar_ends_over_the_parts_as_asked_and_is_longer_under_them() {
    let table = on_table(Shape::Boss, Rotation3::IDENTITY, Angle::ZERO);
    let bar = |length: f64, top: f64| {
        let ends = BarEnds::TopOver(Length::mm(top));
        BarSizes::Own(BarOwn { diameter: Length::mm(16.0), length: Length::mm(length), ends })
    };
    for (length, top) in [12.0, 40.0, 100.0].into_iter().zip([0.0, 0.5, 3.0]) {
        let standing = RoundBar::new(BarAxis::Z, bar(length, top)).expect("a bar");
        let laid = cut_from(&table, standing, Angle::ZERO).expect("a bar over the boss");
        let zero = laid.zero.z;
        assert!((laid.block.max.z + zero - HIGH - top).abs() < NEAR, "{length} long: {:?}", laid.block);
        assert!((laid.block.max.z - laid.block.min.z - length).abs() < NEAR, "{:?}", laid.block);
    }
    let short = RoundBar::new(BarAxis::Z, bar(HIGH + 1.0, 2.0)).expect("a bar");
    let refused = Err(CamRefusal::Stock { fault: StockFault::BarUnderParts });
    assert_eq!(cut_from(&table, short, Angle::ZERO), refused, "a bar that ends inside the parts");
    assert_eq!(RoundBar::new(BarAxis::X, bar(40.0, 1.0)), None, "a lying bar has no top end");
}

/// A BAR A FILE KEPT BEFORE THE OUTLINE WAS MEASURED IS THE BAR IT WAS: grown round the corners of the box of the
/// parts, or of its own sizes with the parts in its middle - the zero of its setup may stand on its edge.
#[test]
fn a_bar_kept_by_an_older_file_keeps_its_size_and_its_place() {
    let table = on_table(Shape::Boss, Rotation3::IDENTITY, Angle::ZERO);
    let asked = MarginsAsked { side: Length::mm(3.0), top: Length::mm(1.5), bottom: Length::mm(2.0) };
    let around: RoundBar =
        ron::from_str("(axis: Z, sizes: Around((side: (mm: 3.0), top: (mm: 1.5), bottom: (mm: 2.0))))")
            .expect("a bar as an older file holds it");
    assert_eq!(around.sizes(), BarSizes::Around(Margins::new(asked).expect("margins")));
    let laid = cut_from(&table, around, Angle::ZERO).expect("the bar as it was");
    let size = laid.block.max - laid.block.min;
    assert!((size.x - ACROSS * 2.0_f64.sqrt() - 6.0).abs() < NEAR, "{size:?}");
    assert!((size.z - HIGH - 3.5).abs() < NEAR, "{size:?}");

    let own: RoundBar = ron::from_str("(axis: Z, sizes: Own((diameter: (mm: 25.0), length: (mm: 30.0))))")
        .expect("a bar as an older file holds it");
    let laid = cut_from(&table, own, Angle::ZERO).expect("the bar as it was");
    assert!((laid.block.max.z + laid.zero.z - f64::midpoint(HIGH, 30.0)).abs() < NEAR, "{:?}", laid.block);
}
