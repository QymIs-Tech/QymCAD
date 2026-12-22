//! THE STOCK AND THE ZERO OF A SETUP: the stock of every kind holds every part of its setup whatever the side it is
//! cut from and its turn on the table, and a zero on the stock stands at the point of its box it names; a zero picked
//! on a part stands on that point of the part; the parts set down on any face of their box rest that face on the
//! bottom of the stock; a setup changed and changed back, its bytes written and read, is the setup it was; every
//! stock, zero, side, place and offset that cannot stand is refused where its check says, and nothing changes.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, brought, span};

use proptest::prelude::*;
use qymcad_cam::{
    Along, BarAxis, BarEnds, BarOwn, BarSizes, BodyStock, BoxPoint, BoxSizes, CamOp, CamRefusal, CamSection, FaceAsk,
    FaceDown, FixedBox, Made, Margins, MarginsAsked, PartCopyId, PartExtent, PartPoint, PartsAt, RecordOp, RestStock,
    RoundBar, Setup, SetupAsk, SetupChangeAsk, SetupId, SetupLaid, SetupSide, Stock, StockFault, TablePlace, XAlong,
    ZeroAt, apply, check, read_section, write_section,
};
use qymcad_math::{Angle, Box3, Length, Point3, Span3, Unit3, Vec3, tol};
use qymcad_toolpath::WorkOffset;

/// The part every setup machines: a block 40 x 30 x 10.
fn part_box() -> Span3 {
    span(Point3::ORIGIN, Vec3 { x: 40.0, y: 30.0, z: 10.0 })
}

/// The part brought in round it that no setup machines: a body a stock is cut from, 5 mm past the part every way
/// across and 15 over it.
fn body_box() -> Span3 {
    span(Point3 { x: -5.0, y: -5.0, z: 0.0 }, Vec3 { x: 50.0, y: 40.0, z: 25.0 })
}

/// A body too small to hold the part: 20 x 20 x 25 at its corner.
fn small_body_box() -> Span3 {
    span(Point3::ORIGIN, Vec3 { x: 20.0, y: 20.0, z: 25.0 })
}

/// A section of the part and the body, and two setups of the part: the one a rest is left by, and the one changed.
struct Bench {
    section: CamSection,
    part: PartCopyId,
    body: PartCopyId,
    small: PartCopyId,
    before: SetupId,
    this: SetupId,
}

/// The part and the body brought in, the part set up twice with the stock and the zero of a fresh setup.
fn bench() -> Bench {
    let Brought { mut section, parts } = brought(&[part_box(), body_box(), small_body_box()]);
    let mut made = Vec::new();
    for _ in 0..2 {
        let ask = SetupAsk::plain(Setup::of(vec![parts[0]]));
        let applied = apply(&section, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup of the part");
        let Made::Setup(id) = applied.made else { panic!("a setup made") };
        made.push(id);
        section = applied.section;
    }
    Bench { section, part: parts[0], body: parts[1], small: parts[2], before: made[0], this: made[1] }
}

/// A kind of stock as drawn, before the section names the body and the setup before.
#[derive(Clone, Copy, Debug)]
enum StockDrawn {
    /// A stock whole of itself.
    Own(Stock),
    /// The body brought in beside the part.
    Body,
    /// What the setup before leaves.
    Rest,
}

impl Bench {
    /// The stock `drawn` names in this section.
    fn stock(&self, drawn: StockDrawn) -> Stock {
        match drawn {
            StockDrawn::Own(stock) => stock,
            StockDrawn::Body => Stock::Body(BodyStock { copy: self.body }),
            StockDrawn::Rest => Stock::Rest(RestStock { after: self.before }),
        }
    }

    /// The box of the world a part stands in.
    fn world_box(&self, part: PartCopyId) -> Span3 {
        let PartExtent::Measured(extent) = self.section.part(part).expect("the part").extent else {
            panic!("a part brought in is measured")
        };
        extent
    }

    /// The corners of the world every stock of `stock` must hold: those of the part, and of the body or of the stock
    /// left by the setup before when it is cut from them.
    fn held_corners(&self, stock: Stock) -> Vec<Point3> {
        let mut corners = self.world_box(self.part).corners().to_vec();
        match stock {
            Stock::Body(body) => {
                // the body stands round the part as in the CAD: both were brought in at the identity, so what tells
                // their places on the table apart is what tells their landings apart
                let shift = |id| self.section.part(id).expect("a part").placed.shift;
                let back = shift(self.part) - shift(body.copy);
                corners.extend(self.world_box(body.copy).shifted(back).corners());
            }
            Stock::Rest(rest) => {
                let before = self.section.setup(rest.after).expect("the setup before");
                corners.extend(common::stock_of(self.section.measured(before).expect("measured")).corners());
            }
            Stock::AroundParts(_) | Stock::Box(_) | Stock::Bar(_) => {}
        }
        corners
    }
}

/// The box of the points `world` in the axes of `laid`.
fn seen_in(laid: SetupLaid, world: &[Point3]) -> Span3 {
    let Box3::Spanned(seen) = world.iter().fold(Box3::Empty, |seen, at| seen.with(laid.in_setup(*at))) else {
        panic!("no point to see")
    };
    seen
}

/// A box held and the box that holds it.
#[derive(Clone, Copy)]
struct Held {
    outer: Span3,
    inner: Span3,
}

/// Whether `outer` holds `inner` within the tolerance of a point: the turns of a setup move a corner by its rounding.
fn holds_near(held: Held) -> bool {
    let Held { outer, inner } = held;
    let near = Vec3 { x: tol::SAME_POINT.mm, y: tol::SAME_POINT.mm, z: tol::SAME_POINT.mm };
    outer.holds(Span3 { min: inner.min + near, max: inner.max - near })
}

/// Margins of each side drawn from none to 50 mm.
fn margins() -> impl Strategy<Value = Margins> {
    (0.0..=50.0_f64, 0.0..=50.0_f64, 0.0..=50.0_f64).prop_map(|(side, top, bottom)| {
        let asked = MarginsAsked { side: Length::mm(side), top: Length::mm(top), bottom: Length::mm(bottom) };
        Margins::new(asked).expect("margins in range")
    })
}

/// Every kind of stock over its range. A box and a bar of their own sizes are drawn past the reach of the part at any
/// turn - 50 mm across X and Y, 10 high, its diagonal across under 71 - so they hold it as their makers ask.
fn stock_drawn() -> impl Strategy<Value = StockDrawn> {
    let axis = prop::sample::select(BarAxis::ALL.to_vec());
    let own_box = (60.0..500.0_f64, 60.0..500.0_f64, 11.0..200.0_f64, 0.0..1.0_f64).prop_map(|(x, y, z, under)| {
        let sizes = BoxSizes { x: Length::mm(x), y: Length::mm(y), z: Length::mm(z) };
        let parts_at = PartsAt { over_bottom: Length::mm(under * (z - 10.0)) };
        Stock::Box(FixedBox::new(sizes, parts_at).expect("a box past the part"))
    });
    let own_bar = (axis.clone(), 80.0..400.0_f64, 60.0..400.0_f64, 0.0..40.0_f64);
    let own_bar = own_bar.prop_map(|(axis, diameter, length, top)| {
        let ends = if axis == BarAxis::Z { BarEnds::TopOver(Length::mm(top)) } else { BarEnds::Middled };
        let own = BarOwn { diameter: Length::mm(diameter), length: Length::mm(length), ends };
        Stock::Bar(RoundBar::new(axis, BarSizes::Own(own)).expect("a bar past the part"))
    });
    let sizes = prop_oneof![margins().prop_map(BarSizes::Around), margins().prop_map(BarSizes::Grown)];
    let grown_bar = (axis, sizes)
        .prop_map(|(axis, sizes)| Stock::Bar(RoundBar::new(axis, sizes).expect("a bar of margins in range")));
    prop_oneof![
        margins().prop_map(|margins| StockDrawn::Own(Stock::AroundParts(margins))),
        own_box.prop_map(StockDrawn::Own),
        own_bar.prop_map(StockDrawn::Own),
        grown_bar.prop_map(StockDrawn::Own),
        Just(StockDrawn::Body),
        Just(StockDrawn::Rest),
    ]
}

/// Every point of the box of a stock.
fn box_point() -> impl Strategy<Value = BoxPoint> {
    let along = || prop::sample::select(Along::ALL.to_vec());
    (along(), along(), along()).prop_map(|(x, y, z)| BoxPoint { x, y, z })
}

/// The two plain sides a setup cuts from.
fn plain_side() -> impl Strategy<Value = SetupSide> {
    prop::sample::select(SetupSide::PLAIN.to_vec())
}

/// A point of the part in the frame of its copy, by where it stands across its box along each axis.
fn on_part(part: PartCopyId, across: Vec3) -> PartPoint {
    let Span3 { min, max } = part_box();
    let at = Point3 {
        x: min.x + across.x * (max.x - min.x),
        y: min.y + across.y * (max.y - min.y),
        z: min.z + across.z * (max.z - min.z),
    };
    PartPoint { part, at }
}

/// Where a point is drawn across the part, from its least side to its most along each axis.
fn across() -> impl Strategy<Value = Vec3> {
    (0.0..=1.0_f64, 0.0..=1.0_f64, 0.0..=1.0_f64).prop_map(|(x, y, z)| Vec3 { x, y, z })
}

/// A zero as drawn: on the stock, or picked on the part.
#[derive(Clone, Copy, Debug)]
enum ZeroDrawn {
    /// A point of the box of the stock.
    Stock(BoxPoint),
    /// A point of the part, by where it stands across its box.
    Picked(Vec3),
}

impl ZeroDrawn {
    /// The zero it names on the part `part`.
    fn on(self, part: PartCopyId) -> ZeroAt {
        match self {
            ZeroDrawn::Stock(point) => ZeroAt::Stock(point),
            ZeroDrawn::Picked(across) => ZeroAt::Picked(on_part(part, across)),
        }
    }
}

/// Every zero over its range.
fn zero_drawn() -> impl Strategy<Value = ZeroDrawn> {
    prop_oneof![box_point().prop_map(ZeroDrawn::Stock), across().prop_map(ZeroDrawn::Picked)]
}

/// The change of the setup `id` to `setup`.
fn change(id: SetupId, setup: Setup) -> CamOp {
    CamOp::Record(RecordOp::ChangeSetup(Box::new(SetupChangeAsk { id, setup })))
}

proptest! {
    /// INVARIANT OVER EVERY KIND: for every stock, side, turn on the table and zero on the stock, the box of the stock
    /// holds the part - and the body or the stock of the setup before it is cut from - in the axes of the setup, and
    /// the zero stands at the point of that box it names.
    #[test]
    fn the_stock_of_every_kind_holds_its_parts_and_the_zero_stands_at_the_point_of_its_box_it_names(
        drawn in stock_drawn(),
        side in plain_side(),
        turn in -180.0..180.0_f64,
        point in box_point(),
    ) {
        let bench = bench();
        let stock = bench.stock(drawn);
        let place = TablePlace { turn: Angle::degrees(turn), ..TablePlace::default() };
        let setup = Setup { stock, side, place, zero: ZeroAt::Stock(point), ..Setup::of(vec![bench.part]) };
        let laid = bench.section.measured(&setup).expect("measured");
        let parts = seen_in(laid, &bench.held_corners(stock));
        let held = Held { outer: laid.block, inner: parts };
        prop_assert!(holds_near(held), "{stock:?}: {:?} does not hold {parts:?}", laid.block);
        // the box is counted from the zero: the point the zero names on it is the origin
        let off = point.on(laid.block).to_vec().length();
        prop_assert!(off <= tol::SAME_POINT.mm, "{point:?} stands {off} mm off the zero on {:?}", laid.block);
    }

    /// A ZERO PICKED ON THE PART stands on that point of the part where its copy is laid, whatever the stock, the side
    /// and the turn on the table; the stock holds the part as ever.
    #[test]
    fn a_zero_picked_on_the_part_stands_on_that_point_of_the_part_in_the_world(
        drawn in stock_drawn(),
        side in plain_side(),
        turn in -180.0..180.0_f64,
        across in across(),
    ) {
        let bench = bench();
        let stock = bench.stock(drawn);
        let picked = on_part(bench.part, across);
        let place = TablePlace { turn: Angle::degrees(turn), ..TablePlace::default() };
        let setup = Setup { stock, side, place, zero: ZeroAt::Picked(picked), ..Setup::of(vec![bench.part]) };
        let laid = bench.section.measured(&setup).expect("measured");
        let wanted = bench.section.part(bench.part).expect("the part").placed.point(picked.at);
        let off = laid.zero.distance(wanted);
        prop_assert!(off <= tol::SAME_POINT.mm, "the zero {:?} is {off} mm off {wanted:?}", laid.zero);
        let parts = seen_in(laid, &bench.held_corners(stock));
        let held = Held { outer: laid.block, inner: parts };
        prop_assert!(holds_near(held), "{stock:?}: {:?} does not hold {parts:?}", laid.block);
    }

    /// ROUND TRIP: a setup changed to any stock, zero, side and offset and changed back is the section it was, byte for
    /// byte; the change writes the bytes the section after it reads back from.
    #[test]
    fn a_setup_changed_and_changed_back_is_the_section_it_was_and_each_step_reads_back_as_written(
        drawn in stock_drawn(),
        zero in zero_drawn(),
        side in plain_side(),
        offset in 1..=99_u16,
    ) {
        let bench = bench();
        let was = bench.section.clone();
        let held = was.setup(bench.this).expect("the setup").clone();
        let asked = Setup {
            stock: bench.stock(drawn),
            zero: zero.on(bench.part),
            side,
            offset: WorkOffset::new(offset).expect("an offset"),
            ..held.clone()
        };
        prop_assume!(asked != held);
        let changed = apply(&was, &change(bench.this, asked.clone())).expect("the setup changed");
        prop_assert_eq!(changed.section.setup(bench.this), Some(&asked));
        prop_assert_eq!(read_section(&changed.change.main), Ok(changed.section.clone()));
        // undone: the section before it, from its own bytes
        prop_assert_eq!(read_section(&write_section(&was).expect("written")), Ok(was.clone()));
        let back = apply(&changed.section, &change(bench.this, held)).expect("the setup changed back");
        prop_assert_eq!(&back.section, &was);
        prop_assert_eq!(write_section(&back.section), write_section(&was));
    }
}

/// A face of the part set down and the plain side it is the same setup as.
struct SideFace {
    normal: Unit3,
    side: SetupSide,
}

/// THE PARTS SET DOWN ON EACH FACE OF THEIR BOX: the face rests on the bottom of a stock of no margin, every other
/// corner of the part over it; the bottom face set down is the setup cut from the top, the top face set down the one
/// cut from the bottom.
#[test]
fn the_parts_set_down_on_any_face_rest_that_face_on_the_bottom_of_the_stock() {
    let bench = bench();
    let none = MarginsAsked { side: Length::mm(0.0), top: Length::mm(0.0), bottom: Length::mm(0.0) };
    let stock = Stock::AroundParts(Margins::new(none).expect("no margin"));
    let plain = |side| {
        let setup = Setup { stock, side, ..Setup::of(vec![bench.part]) };
        bench.section.measured(&setup).expect("measured")
    };
    let normals = [Unit3::X, Unit3::X.reversed(), Unit3::Y, Unit3::Y.reversed(), Unit3::Z, Unit3::Z.reversed()];
    let world = bench.world_box(bench.part);
    let middle = world.centre();
    for normal in normals {
        let face = FaceDown::new(FaceAsk { part: bench.part, normal, x: XAlong::World })
            .expect("a face of the box lays a frame");
        let laid = plain(SetupSide::OnFace(face));
        let corners = world.corners();
        let parts = seen_in(laid, &corners);
        assert!(laid.block.corners_off(parts) <= tol::SAME_POINT.mm, "{normal:?}: {:?} is not {parts:?}", laid.block);
        for corner in corners {
            let height = laid.in_setup(corner).z - laid.block.min.z;
            let on_face = (corner - middle).dot(normal.get()) > 0.0;
            if on_face {
                assert!(height.abs() <= tol::SAME_POINT.mm, "{normal:?}: the corner {corner:?} stands {height} up");
            } else {
                assert!(height > tol::SAME_POINT.mm, "{normal:?}: the corner {corner:?} is not over the face");
            }
        }
    }
    for SideFace { normal, side } in [
        SideFace { normal: Unit3::Z.reversed(), side: SetupSide::Top },
        SideFace { normal: Unit3::Z, side: SetupSide::Bottom },
    ] {
        let face = FaceDown::new(FaceAsk { part: bench.part, normal, x: XAlong::World })
            .expect("a face of the box lays a frame");
        let on_face = plain(SetupSide::OnFace(face));
        let by_side = plain(side);
        assert!(on_face.block.corners_off(by_side.block) <= tol::SAME_POINT.mm, "{side:?}: another stock");
        assert!(on_face.zero.distance(by_side.zero) <= tol::SAME_POINT.mm, "{side:?}: another zero");
    }
}

/// What a maker of sizes does with what it is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// It makes it.
    Made,
    /// It refuses it.
    Refused,
}

/// What `made` tells of its maker.
fn outcome<T>(made: Option<&T>) -> Outcome {
    if made.is_some() { Outcome::Made } else { Outcome::Refused }
}

/// One ask of a maker of sizes: what it is, what the maker did and what it must do.
struct Edge {
    what: &'static str,
    got: Outcome,
    wanted: Outcome,
}

/// The makers of the sizes of a stock, each asked at its edges: what they make and what they refuse.
#[test]
fn the_sizes_of_a_stock_are_made_inside_their_range_and_refused_past_it() {
    let mm = Length::mm;
    let margin = |side: f64, top: f64, bottom: f64| {
        outcome(Margins::new(MarginsAsked { side: mm(side), top: mm(top), bottom: mm(bottom) }).as_ref())
    };
    let fixed = |x: f64, z: f64, over: f64| {
        let sizes = BoxSizes { x: mm(x), y: mm(50.0), z: mm(z) };
        outcome(FixedBox::new(sizes, PartsAt { over_bottom: mm(over) }).as_ref())
    };
    let bar = |axis: BarAxis, diameter: f64, length: f64| {
        let own = BarOwn { diameter: mm(diameter), length: mm(length), ends: BarEnds::Middled };
        outcome(RoundBar::new(axis, BarSizes::Own(own)).as_ref())
    };
    let edge = |what, got, wanted| Edge { what, got, wanted };
    let most = Margins::MOST.mm;
    let longest = FixedBox::MOST.mm;
    let mut edges = vec![
        edge("no margin", margin(0.0, 0.0, 0.0), Outcome::Made),
        edge("the most margins", margin(most, most, most), Outcome::Made),
        edge("a side below zero", margin(-0.1, 1.0, 0.0), Outcome::Refused),
        edge("a top past the most", margin(1.0, most + 0.1, 0.0), Outcome::Refused),
        edge("a bottom below zero", margin(1.0, 1.0, -0.1), Outcome::Refused),
        edge("a side not a number", margin(f64::NAN, 1.0, 0.0), Outcome::Refused),
        edge("a top of no end", margin(1.0, f64::INFINITY, 0.0), Outcome::Refused),
        edge("a box on its bottom", fixed(50.0, 20.0, 0.0), Outcome::Made),
        edge("a box of the longest side", fixed(longest, 20.0, 5.0), Outcome::Made),
        edge("a box of no length", fixed(0.0, 20.0, 0.0), Outcome::Refused),
        edge("a box past the longest", fixed(longest + 0.1, 20.0, 0.0), Outcome::Refused),
        edge("parts under its bottom", fixed(50.0, 20.0, -0.1), Outcome::Refused),
        edge("parts at its top", fixed(50.0, 20.0, 20.0), Outcome::Refused),
        edge("parts at no number", fixed(50.0, 20.0, f64::NAN), Outcome::Refused),
    ];
    for axis in BarAxis::ALL {
        edges.push(edge("a bar", bar(axis, 60.0, 100.0), Outcome::Made));
        edges.push(edge("a bar of no diameter", bar(axis, 0.0, 100.0), Outcome::Refused));
        edges.push(edge("a bar past the longest", bar(axis, 60.0, longest + 0.1), Outcome::Refused));
    }
    for Edge { what, got, wanted } in edges {
        assert_eq!(got, wanted, "{what}");
    }
}

/// One setup asked and the refusal it meets.
struct Refused {
    what: &'static str,
    op: CamOp,
    refusal: CamRefusal,
}

/// EVERY STOCK, ZERO, SIDE, PLACE AND OFFSET THAT CANNOT STAND, made or changed: refused where its check says, and
/// nothing changes. Values a file may hold that the makers refuse come in as a file reads them.
#[test]
fn every_setup_that_cannot_stand_is_refused_where_its_check_says_and_nothing_changes() {
    let bench = bench();
    let Bench { part, body, small: small_body, this, .. } = bench;
    let section = &bench.section;
    let mm = Length::mm;
    let of = |stock| Setup { stock, ..Setup::of(vec![part]) };
    let small = BoxSizes { x: mm(10.0), y: mm(10.0), z: mm(5.0) };
    let small_box = FixedBox::new(small, PartsAt { over_bottom: mm(0.0) }).expect("a small box");
    let thin = BarOwn { diameter: mm(10.0), length: mm(10.0), ends: BarEnds::Middled };
    let thin_bar = RoundBar::new(BarAxis::Z, BarSizes::Own(thin)).expect("a thin bar");
    let far = SetupId::of_raw(99);
    let bottom_below: Margins =
        ron::from_str("(side: (mm: 1.0), top: (mm: 1.0), bottom: (mm: -1.0))").expect("margins as a file holds them");
    let flat = "(sizes: (x: (mm: 0.0), y: (mm: 50.0), z: (mm: 20.0)), parts_at: (over_bottom: (mm: 0.0)))";
    let flat_box: FixedBox = ron::from_str(flat).expect("a box as a file holds it");
    let no_offset: WorkOffset = ron::from_str("(index: 0)").expect("an offset as a file holds it");
    let face = FaceDown::new(FaceAsk { part: body, normal: Unit3::Z.reversed(), x: XAlong::World }).expect("a face");
    let far_place = TablePlace { x: mm(TablePlace::MOST.mm + 1.0), ..TablePlace::default() };
    let add = |setup| CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(setup))));
    let rows = [
        Refused {
            what: "a box under the part",
            op: add(of(Stock::Box(small_box))),
            refusal: CamRefusal::Stock { fault: StockFault::BoxUnderParts },
        },
        Refused {
            what: "a bar under the part",
            op: change(this, of(Stock::Bar(thin_bar))),
            refusal: CamRefusal::Stock { fault: StockFault::BarUnderParts },
        },
        Refused {
            what: "a body under the part",
            op: add(of(Stock::Body(BodyStock { copy: small_body }))),
            refusal: CamRefusal::Stock { fault: StockFault::BodyUnderParts },
        },
        Refused {
            what: "the part its own stock",
            op: add(of(Stock::Body(BodyStock { copy: part }))),
            refusal: CamRefusal::StockIsPart { part },
        },
        Refused {
            what: "the rest of no setup",
            op: change(this, of(Stock::Rest(RestStock { after: far }))),
            refusal: CamRefusal::NoSuchSetup { setup: far },
        },
        Refused {
            what: "margins of a bottom below zero",
            op: add(of(Stock::AroundParts(bottom_below))),
            refusal: CamRefusal::MarginOutOfRange,
        },
        Refused {
            what: "a box of no length",
            op: add(of(Stock::Box(flat_box))),
            refusal: CamRefusal::MarginOutOfRange,
        },
        Refused {
            what: "a zero on a part out of the setup",
            op: add(Setup {
                zero: ZeroAt::Picked(PartPoint { part: body, at: Point3::ORIGIN }),
                ..Setup::of(vec![part])
            }),
            refusal: CamRefusal::ZeroOffParts { part: body },
        },
        Refused {
            what: "a face of a part out of the setup",
            op: change(this, Setup { side: SetupSide::OnFace(face), ..Setup::of(vec![part]) }),
            refusal: CamRefusal::FaceOffParts { part: body },
        },
        Refused {
            what: "a place past the table",
            op: add(Setup { place: far_place, ..Setup::of(vec![part]) }),
            refusal: CamRefusal::PlaceOutOfRange,
        },
        Refused {
            what: "an offset of none",
            op: change(this, Setup { offset: no_offset, ..Setup::of(vec![part]) }),
            refusal: CamRefusal::NoSuchOffset,
        },
    ];
    let bytes = write_section(section).expect("written");
    for Refused { what, op, refusal: refused } in rows {
        assert_eq!(check(section, &op), Some(refused), "{what}");
        assert_eq!(apply(section, &op).map(|applied| applied.section), Err(refused), "{what}");
    }
    assert_eq!(write_section(section), Ok(bytes), "a refusal changed the section");
}

/// A CHAIN OF RESTS THAT LOOPS IS NEVER KEPT: a setup made the rest of itself, or the rest of a setup that is its own
/// rest, is refused at the change that would close the loop - a section kept with it measures no stock.
#[test]
fn a_chain_of_rests_that_loops_is_refused_at_the_change_that_would_close_it() {
    let bench = bench();
    let Bench { part, before, this, .. } = bench;
    let rest_of = |after| Setup { stock: Stock::Rest(RestStock { after }), ..Setup::of(vec![part]) };
    let itself = apply(&bench.section, &change(before, rest_of(before)));
    assert!(
        matches!(itself.as_ref().map(|applied| applied.section.whole()), Err(CamRefusal::RestNotBefore { .. })),
        "a setup made the rest of itself: {:?}",
        itself.map(|applied| applied.made)
    );
    let rested = apply(&bench.section, &change(this, rest_of(before))).expect("a rest of the setup before");
    assert!(rested.section.whole(), "a rest of the setup before is no section");
    let looped = apply(&rested.section, &change(before, rest_of(this)));
    assert!(
        matches!(looped.as_ref().map(|applied| applied.section.whole()), Err(CamRefusal::RestNotBefore { .. })),
        "two setups each the rest of the other: {:?}",
        looped.map(|applied| applied.made)
    );
}

/// A BODY TAKEN AS STOCK STARTS THE RUN ROUND THE PART AS IT STANDS IN THE CAD: the body brought in round the part is
/// laid beside it on the table; moved back by [`CamSection::body_stands_by`], as the run of the setup moves it, its
/// triangles stand over every corner of the part up to the top of the body, and nothing of it stands where its copy
/// lies on the table.
#[test]
fn a_body_taken_as_stock_starts_the_run_round_the_part_as_it_stands_in_the_cad() {
    let bench = bench();
    let setup = Setup { stock: Stock::Body(BodyStock { copy: bench.body }), ..Setup::of(vec![bench.part]) };
    let laid = bench.section.measured(&setup).expect("a setup of the body");
    let by = bench.section.body_stands_by(&setup).expect("the body moved back");
    let body = bench.world_box(bench.body);
    let mesh = qymcad_mesh::Mesh::cuboid(body.shifted(by)).expect("the box of the body");
    let triangles: Vec<qymcad_mesh::Triangle3> = mesh
        .placed_triangles()
        .map(|one| qymcad_mesh::Triangle3 { corners: one.corners.map(|corner| laid.in_setup(corner)) })
        .collect();
    let run = qymcad_cam::simulate(qymcad_cam::SimAsk {
        stopped: &|| false,
        setup: laid,
        operations: &[],
        rates: common::rates(),
        parts: None,
        start: qymcad_cam::StockStart::Body(&triangles),
        fixtures: &qymcad_cam::FixturesLaid::default(),
        nose: None,
    })
    .expect("a run of nothing");
    let start = run.stock_at(0.0, None);
    let top = laid.in_setup(Point3 { z: body.shifted(by).max.z, ..body.shifted(by).min }).z;
    let part = bench.world_box(bench.part);
    // a hair in from each corner, so the probe lands on a cell of the part and not on the edge of the grid
    for corner in part.grown(Length::mm(-0.5)).corners() {
        let height = start.left().height_over(laid.in_setup(corner).flat()).map(f64::from);
        assert!(
            height.is_some_and(|height| (height - top).abs() <= 1.0),
            "over the corner {corner:?} of the part the start stands at {height:?}, the top of the body at {top}"
        );
    }
    let aside = laid.in_setup(body.centre()).flat();
    let there = start.left().height_over(aside).map(f64::from);
    assert!(
        there.is_none_or(|height| height <= laid.in_setup(part.min).z + 1.0),
        "the start stands where the copy of the body lies on the table, at {there:?}"
    );
}
