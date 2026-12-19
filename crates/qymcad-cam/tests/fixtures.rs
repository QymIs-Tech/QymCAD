//! THE CLAMPS OF A SETUP AS STEPS OF THE SECTION: a clamp put, changed and taken out, each one step that writes the
//! bytes the section after it reads back from, a change changed back ending where it began and an id never given
//! twice; a setup taken out takes its clamps, one copied copies them; every clamp that cannot hold the stock is
//! refused where its check says, and nothing changes. A clamp stands with its bottom on the table, on the top of the
//! stock, on the face it was put on or where its copy is drawn, its middle off the middle of the stock as put; its
//! boxes are those of its sizes.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, brought, span};

use proptest::prelude::*;
use qymcad_cam::{
    BlockSize, BoltSize, CamOp, CamRefusal, CamSection, Fixture, FixtureAt, FixtureBox, FixtureBoxOf, FixtureChangeAsk,
    FixtureId, FixtureRefusal, FixtureShape, FixtureStands, Made, PartCopyId, RecordOp, RemoveAsk, Setup, SetupAsk,
    SetupCopyAsk, SetupId, StrapSize, apply, check, read_section, write_section,
};
use qymcad_math::{Angle, Box3, Length, Point3, Span3, Vec3, tol};

/// Two parts of 10 mm a side, the first on a setup, the second brought in to be the copy a clamp is.
struct Bench {
    section: CamSection,
    cut: PartCopyId,
    held: PartCopyId,
    setup: SetupId,
}

/// The two parts brought in and the first set up with a fresh stock: a box of 14 x 14 x 11 round its middle.
fn bench() -> Bench {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit, unit]);
    let ask = SetupAsk::plain(Setup::of(vec![parts[0]]));
    let applied = apply(&section, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup");
    let Made::Setup(setup) = applied.made else { panic!("a setup made") };
    Bench { section: applied.section, cut: parts[0], held: parts[1], setup }
}

/// `op` applied, its section and what it made.
fn applied(section: &CamSection, op: &RecordOp) -> qymcad_cam::Applied {
    apply(section, &CamOp::Record(op.clone())).unwrap_or_else(|refusal| panic!("{op:?}: {refusal:?}"))
}

/// The section with `fixture` put into it, and the id it was given.
fn put(section: &CamSection, fixture: Fixture) -> FixtureMade {
    let done = applied(section, &RecordOp::AddFixture(fixture));
    let Made::Fixture(id) = done.made else { panic!("a clamp made") };
    FixtureMade { section: done.section, id }
}

/// A section after a clamp was put, and the clamp's id.
struct FixtureMade {
    section: CamSection,
    id: FixtureId,
}

/// A block of the sizes given, mm.
fn block(sizes: Vec3) -> BlockSize {
    BlockSize { length: Length::mm(sizes.x), width: Length::mm(sizes.y), height: Length::mm(sizes.z) }
}

/// Sizes of a simple clamp, from 1 to 30 mm each.
fn sizes() -> impl Strategy<Value = Vec3> {
    (1.0..30.0_f64, 1.0..30.0_f64, 1.0..30.0_f64).prop_map(|(x, y, z)| Vec3 { x, y, z })
}

/// Every simple shape of a clamp, no larger than 30 mm across.
fn shape() -> impl Strategy<Value = FixtureShape> {
    let bolt = |sizes: Vec3| BoltSize { diameter: Length::mm(sizes.x), height: Length::mm(sizes.z) };
    prop_oneof![
        sizes().prop_map(|sizes| FixtureShape::Block(block(sizes))),
        sizes().prop_map(|sizes| FixtureShape::ViseJaw(block(sizes))),
        sizes().prop_map(move |sizes| FixtureShape::Bolt(bolt(sizes))),
        (sizes(), sizes()).prop_map(move |(bar, through)| {
            FixtureShape::Strap(StrapSize { bar: block(bar), bolt: bolt(through) })
        }),
    ]
}

/// A place 40 to 500 mm from the middle of the stock, any way round and any turn, on the table, on the stock or on a
/// face up to 50 mm over the table: past the 7 mm the stock reaches from its middle and the 22 a clamp of 30 mm reaches
/// from its own.
fn beside() -> impl Strategy<Value = FixtureAt> {
    let stands = prop_oneof![
        prop::sample::select(FixtureStands::ALL.to_vec()),
        (0.0..50.0_f64).prop_map(|over| FixtureStands::Face { over: Length::mm(over) }),
    ];
    (40.0..500.0_f64, 0.0..360.0_f64, -180.0..180.0_f64, stands).prop_map(|(off, way, turn, stands)| FixtureAt {
        x: Length::mm(off * way.to_radians().cos()),
        y: Length::mm(off * way.to_radians().sin()),
        turn: Angle::degrees(turn),
        stands,
    })
}

proptest! {
    /// ROUND TRIP OF THE STEPS OF A CLAMP: put, changed, changed back and taken out, each step reads back from the
    /// bytes it writes; the change changed back is the section after the put; the section before reads back from its
    /// own bytes (the step undone); a clamp put again after one was taken out takes an id of its own.
    #[test]
    fn a_clamp_put_changed_and_taken_out_reads_back_at_every_step_and_its_id_is_never_given_again(
        first_shape in shape(),
        first_at in beside(),
        second_shape in shape(),
        second_at in beside(),
    ) {
        let bench = bench();
        let before = bench.section.clone();
        let one = Fixture { setup: bench.setup, shape: first_shape, at: first_at };
        let other = Fixture { setup: bench.setup, shape: second_shape, at: second_at };
        prop_assume!(one != other);
        let made = put(&before, one);
        prop_assert_eq!(made.section.fixture(made.id), Some(&one));
        prop_assert_eq!(made.section.fixtures_of(bench.setup).count(), 1);
        prop_assert_eq!(read_section(&write_section(&made.section).expect("written")), Ok(made.section.clone()));
        prop_assert_eq!(read_section(&write_section(&before).expect("written")), Ok(before.clone()));
        let to = |fixture| RecordOp::ChangeFixture(FixtureChangeAsk { id: made.id, fixture });
        let changed = applied(&made.section, &to(other));
        prop_assert_eq!(changed.section.fixture(made.id), Some(&other));
        prop_assert_eq!(read_section(&changed.change.main), Ok(changed.section.clone()));
        let back = applied(&changed.section, &to(one));
        prop_assert_eq!(&back.section, &made.section);
        let gone = applied(&made.section, &RecordOp::RemoveFixtures(vec![made.id]));
        prop_assert_eq!(gone.section.fixture(made.id), None);
        prop_assert_eq!(gone.section.fixtures().count(), 0);
        prop_assert_eq!(read_section(&gone.change.main), Ok(gone.section.clone()));
        let again = put(&gone.section, one);
        prop_assert!(again.id != made.id, "the id {:?} given twice", made.id);
    }
}

/// A SETUP TAKEN OUT TAKES ITS CLAMPS, ONE COPIED COPIES THEM onto the copy and leaves the first its own.
#[test]
fn a_setup_taken_out_takes_its_clamps_and_one_copied_copies_them() {
    let bench = bench();
    let strap = FixtureShape::Strap(StrapSize {
        bar: block(Vec3 { x: 30.0, y: 8.0, z: 4.0 }),
        bolt: BoltSize { diameter: Length::mm(6.0), height: Length::mm(12.0) },
    });
    let on_stock = FixtureAt { stands: FixtureStands::Stock, ..FixtureAt::default() };
    let made = put(&bench.section, Fixture { setup: bench.setup, shape: strap, at: on_stock });
    let copied = applied(&made.section, &RecordOp::DuplicateSetup(SetupCopyAsk { id: bench.setup, kit: None }));
    let Made::Setup(copy) = copied.made else { panic!("a setup copied") };
    let shapes = |section: &CamSection, setup| -> Vec<Fixture> {
        section.fixtures_of(setup).map(|entry| Fixture { setup: bench.setup, ..*entry.fixture }).collect()
    };
    assert_eq!(shapes(&copied.section, copy), shapes(&made.section, bench.setup), "the copy holds other clamps");
    assert_eq!(copied.section.fixtures_of(bench.setup).count(), 1, "the first setup lost its clamp");
    let gone = applied(&copied.section, &RecordOp::RemoveSetup(bench.setup));
    assert_eq!(gone.section.fixtures_of(bench.setup).count(), 0, "a clamp of a setup taken out stays");
    assert_eq!(gone.section.fixtures().count(), 1, "the clamp of the copy went with the first");
    assert!(gone.section.whole(), "a section of a clamp of no setup");
}

/// One step asked and what it meets: a refusal, or `None` for a step that runs.
struct Row {
    what: &'static str,
    op: RecordOp,
    refused: Option<CamRefusal>,
}

/// The section a table of clamps is asked of: the bench with the second part put as a clamp.
struct Asked<'a> {
    section: &'a CamSection,
    cut: PartCopyId,
    held: PartCopyId,
    setup: SetupId,
    copy: FixtureId,
}

/// The clamps standing on a face over the table asked of `asked` and what each meets: inside the stock under its top
/// refused, beside it or over its top put, under the table refused.
fn face_rows(asked: &Asked<'_>) -> Vec<Row> {
    let mm = Length::mm;
    let most = mm(2000.0);
    let jaw = block(Vec3 { x: 30.0, y: 10.0, z: 20.0 });
    let fixture = |shape, at| Fixture { setup: asked.setup, shape, at };
    let table = |x: f64, y: f64| FixtureAt { x: mm(x), y: mm(y), ..FixtureAt::default() };
    let add = |fixture| RecordOp::AddFixture(fixture);
    let row = |what, op, refused| Row { what, op, refused };
    let clamp = |refused| Some(CamRefusal::Fixture { fixture: refused });
    vec![
        row(
            "a jaw on a face under the top of the stock, inside it",
            add(fixture(
                FixtureShape::ViseJaw(jaw),
                FixtureAt { stands: FixtureStands::Face { over: mm(5.0) }, ..table(0.0, 0.0) },
            )),
            clamp(FixtureRefusal::InsideStock),
        ),
        row(
            "a jaw on a face under the top of the stock, beside it",
            add(fixture(
                FixtureShape::ViseJaw(jaw),
                FixtureAt { stands: FixtureStands::Face { over: mm(5.0) }, ..table(0.0, 20.0) },
            )),
            None,
        ),
        row(
            "a block on a face over the top of the stock",
            add(fixture(
                FixtureShape::Block(jaw),
                FixtureAt { stands: FixtureStands::Face { over: mm(30.0) }, ..table(0.0, 0.0) },
            )),
            None,
        ),
        row(
            "a jaw on a face under the table",
            add(fixture(
                FixtureShape::ViseJaw(jaw),
                FixtureAt { stands: FixtureStands::Face { over: mm(-1.0) }, ..table(0.0, 20.0) },
            )),
            clamp(FixtureRefusal::SizeOutOfRange { size: mm(-1.0), most }),
        ),
    ]
}

/// The steps of a clamp asked of `asked` and what each meets.
fn rows(asked: &Asked<'_>) -> Vec<Row> {
    let Asked { section, cut, held, setup, copy } = *asked;
    let mm = Length::mm;
    let most = mm(2000.0);
    let jaw = block(Vec3 { x: 30.0, y: 10.0, z: 20.0 });
    let fixture = |shape, at| Fixture { setup, shape, at };
    let table = |x: f64, y: f64| FixtureAt { x: mm(x), y: mm(y), ..FixtureAt::default() };
    let add = |fixture| RecordOp::AddFixture(fixture);
    let change = |id, fixture| RecordOp::ChangeFixture(FixtureChangeAsk { id, fixture });
    let far = FixtureId::of_raw(99);
    let row = |what, op, refused| Row { what, op, refused };
    let clamp = |refused| Some(CamRefusal::Fixture { fixture: refused });
    vec![
        row("a jaw beside the stock", add(fixture(FixtureShape::ViseJaw(jaw), table(0.0, 20.0))), None),
        row(
            "a strap on the stock",
            add(fixture(
                FixtureShape::Strap(StrapSize { bar: jaw, bolt: BoltSize { diameter: mm(6.0), height: mm(10.0) } }),
                FixtureAt { stands: FixtureStands::Stock, ..FixtureAt::default() },
            )),
            None,
        ),
        row(
            "a block of no length",
            add(fixture(FixtureShape::Block(block(Vec3 { x: 0.0, y: 10.0, z: 10.0 })), table(0.0, 30.0))),
            clamp(FixtureRefusal::SizeOutOfRange { size: mm(0.0), most }),
        ),
        row(
            "a bolt past the most",
            add(fixture(FixtureShape::Bolt(BoltSize { diameter: mm(8.0), height: mm(2001.0) }), table(0.0, 30.0))),
            clamp(FixtureRefusal::SizeOutOfRange { size: mm(2001.0), most }),
        ),
        row(
            "a jaw past the table",
            add(fixture(FixtureShape::ViseJaw(jaw), table(10_001.0, 0.0))),
            clamp(FixtureRefusal::TooFar { off: mm(10_001.0) }),
        ),
        row(
            "a jaw on the table inside the stock",
            add(fixture(FixtureShape::ViseJaw(jaw), table(0.0, 0.0))),
            clamp(FixtureRefusal::InsideStock),
        ),
        row(
            "a block on the table across the edge of the stock",
            add(fixture(FixtureShape::Block(jaw), table(0.0, 8.0))),
            clamp(FixtureRefusal::InsideStock),
        ),
        row(
            "the copy of the part cut",
            add(fixture(FixtureShape::Copy(cut), FixtureAt::default())),
            Some(CamRefusal::Fixture { fixture: FixtureRefusal::CopyMachined { part: cut } }),
        ),
        row(
            "the copy of no part",
            add(fixture(FixtureShape::Copy(section.next()), FixtureAt::default())),
            Some(CamRefusal::NoSuchPart { part: section.next() }),
        ),
        row(
            "a clamp of no setup",
            add(Fixture { setup: SetupId::of_raw(99), ..fixture(FixtureShape::ViseJaw(jaw), table(0.0, 20.0)) }),
            Some(CamRefusal::NoSuchSetup { setup: SetupId::of_raw(99) }),
        ),
        row(
            "a change of no clamp",
            change(far, fixture(FixtureShape::ViseJaw(jaw), table(0.0, 20.0))),
            Some(CamRefusal::NoSuchFixture { fixture: far }),
        ),
        row(
            "a change to what it is",
            change(copy, *section.fixture(copy).expect("the clamp held")),
            Some(CamRefusal::FixtureUnchanged { fixture: copy }),
        ),
        row(
            "a change into the stock",
            change(copy, fixture(FixtureShape::ViseJaw(jaw), table(0.0, 0.0))),
            clamp(FixtureRefusal::InsideStock),
        ),
        row("no clamp taken out", RecordOp::RemoveFixtures(Vec::new()), Some(CamRefusal::NothingToAdd)),
        row(
            "a clamp not held taken out",
            RecordOp::RemoveFixtures(vec![copy, far]),
            Some(CamRefusal::NoSuchFixture { fixture: far }),
        ),
        row(
            "the copy a clamp is set up to be cut",
            RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup::of(vec![held])))),
            Some(CamRefusal::Fixture { fixture: FixtureRefusal::CopyMachined { part: held } }),
        ),
    ]
}

/// EVERY CLAMP THAT CANNOT HOLD THE STOCK, put or changed, and every step of a clamp not held: refused where its check
/// says, and nothing changes; the clamps that can, beside them, run.
#[test]
fn every_clamp_that_cannot_hold_the_stock_is_refused_where_its_check_says_and_nothing_changes() {
    let bench = bench();
    let Bench { cut, held, setup, .. } = bench;
    let copy = put(&bench.section, Fixture { setup, shape: FixtureShape::Copy(held), at: FixtureAt::default() });
    let section = &copy.section;
    let asked = Asked { section, cut, held, setup, copy: copy.id };
    let rows = rows(&asked).into_iter().chain(face_rows(&asked));
    let bytes = write_section(section).expect("written");
    for Row { what, op, refused } in rows {
        let op = CamOp::Record(op);
        assert_eq!(check(section, &op), refused, "{what}");
        if let Some(refused) = refused {
            assert_eq!(apply(section, &op).map(|done| done.section), Err(refused), "{what}");
        }
    }
    // the part a clamp is the copy of stays while the clamp does
    let taken = CamOp::Remove(RemoveAsk { part: held });
    assert_eq!(check(section, &taken), Some(CamRefusal::PartIsFixture { part: held, fixture: copy.id }));
    assert_eq!(write_section(section), Ok(bytes), "a refusal changed the section");
}

/// A CLAMP STANDS WHERE IT IS PUT: its bottom on the table, on the top of the stock, on a face `over` the table, or
/// where its copy is drawn - on the table while that is not known; its middle off the middle of the stock by its x and
/// y, the drawn place moved the same.
#[test]
fn a_clamp_stands_on_the_table_the_stock_a_face_or_where_it_is_drawn() {
    let bench = bench();
    let setup = bench.section.setup(bench.setup).expect("the setup");
    let laid = bench.section.measured(setup).expect("measured");
    let middle = laid.block.centre();
    let drawn = Point3 { x: 40.0, y: -15.0, z: 3.0 };
    let at = |stands| FixtureAt { x: Length::mm(12.0), y: Length::mm(-7.0), turn: Angle::ZERO, stands };
    let off = Vec3 { x: 12.0, y: -7.0, z: 0.0 };
    let stood = |stands, drawn, law| Stood { stands, drawn, law };
    let rows = [
        stood(FixtureStands::Table, None, Point3 { z: laid.block.min.z, ..middle }),
        stood(FixtureStands::Stock, None, Point3 { z: laid.block.max.z, ..middle }),
        stood(FixtureStands::Face { over: Length::mm(4.5) }, None, Point3 { z: laid.block.min.z + 4.5, ..middle }),
        stood(FixtureStands::AsDrawn, Some(drawn), drawn),
        stood(FixtureStands::AsDrawn, None, Point3 { z: laid.block.min.z, ..middle }),
    ];
    for row in rows {
        let fixture = Fixture { setup: bench.setup, shape: FixtureShape::Copy(bench.held), at: at(row.stands) };
        let law = row.law + off;
        let at = fixture.frame(laid, row.drawn).point(Point3::ORIGIN);
        assert!(at.distance(law) < 1e-9, "{:?} drawn {:?}: {at:?}, the law {law:?}", row.stands, row.drawn);
    }
}

/// Where a clamp standing on `stands`, its copy drawn at `drawn`, has the middle of its bottom by the law, before its
/// x and y move it.
struct Stood {
    stands: FixtureStands,
    drawn: Option<Point3>,
    law: Point3,
}

/// THE BOXES OF A CLAMP are those of its sizes: a bar round its middle from its bottom up, a bolt of its diameter over
/// the bar of a strap or from the bottom of a bolt alone; none for a copy.
#[test]
fn the_boxes_of_a_clamp_are_those_of_its_sizes() {
    let bar = block(Vec3 { x: 30.0, y: 10.0, z: 6.0 });
    let bolt = BoltSize { diameter: Length::mm(8.0), height: Length::mm(20.0) };
    let span = |min: Vec3, max: Vec3| Span3 { min: Point3::ORIGIN + min, max: Point3::ORIGIN + max };
    let bar_box = FixtureBox {
        of: FixtureBoxOf::Bar,
        span: span(Vec3 { x: -15.0, y: -5.0, z: 0.0 }, Vec3 { x: 15.0, y: 5.0, z: 6.0 }),
    };
    let bolt_over = |bottom: f64| FixtureBox {
        of: FixtureBoxOf::Bolt,
        span: span(Vec3 { x: -4.0, y: -4.0, z: bottom }, Vec3 { x: 4.0, y: 4.0, z: bottom + 20.0 }),
    };
    assert_eq!(FixtureShape::Block(bar).boxes(), vec![bar_box]);
    assert_eq!(FixtureShape::ViseJaw(bar).boxes(), vec![bar_box]);
    assert_eq!(FixtureShape::Bolt(bolt).boxes(), vec![bolt_over(0.0)]);
    assert_eq!(FixtureShape::Strap(StrapSize { bar, bolt }).boxes(), vec![bar_box, bolt_over(6.0)]);
    let bench = bench();
    assert_eq!(FixtureShape::Copy(bench.held).boxes(), Vec::new());
}

proptest! {
    /// THE BOXES OF ANY SIMPLE CLAMP HOLD ITS MESH AND NOTHING MORE: the box the union of its boxes spans is the box of
    /// its mesh, the bottom of the first box at zero.
    #[test]
    fn the_boxes_of_any_clamp_together_span_the_box_of_its_mesh(clamp in shape()) {
        let mesh = clamp.mesh().expect("meshed").expect("a simple clamp has its mesh");
        let Box3::Spanned(meshed) = mesh.bounds() else { panic!("a clamp of no point") };
        let boxes = clamp.boxes();
        prop_assert!(!boxes.is_empty());
        let together = boxes.iter().fold(Box3::Empty, |all, one| all.union(Box3::Spanned(one.span)));
        let Box3::Spanned(together) = together else { panic!("no box") };
        let near = |one: Point3, other: Point3| (one - other).length() <= tol::SAME_POINT.mm;
        prop_assert!(near(together.min, meshed.min), "{:?} under {:?}", together, meshed);
        prop_assert!(near(together.max, meshed.max), "{:?} over {:?}", together, meshed);
        prop_assert!(boxes[0].span.min.z.abs() <= tol::SAME_POINT.mm);
    }
}
