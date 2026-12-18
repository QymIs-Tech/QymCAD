//! THE CLAMPS OF A SETUP AS STEPS OF THE SECTION: a clamp put, changed and taken out, each one step that writes the
//! bytes the section after it reads back from, a change changed back ending where it began and an id never given
//! twice; a setup taken out takes its clamps, one copied copies them; every clamp that cannot hold the stock is
//! refused where its check says, and nothing changes.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, brought, span};

use proptest::prelude::*;
use qymcad_cam::{
    BlockSize, BoltSize, CamOp, CamRefusal, CamSection, Fixture, FixtureAt, FixtureChangeAsk, FixtureId,
    FixtureRefusal, FixtureShape, FixtureStands, Made, PartCopyId, RecordOp, RemoveAsk, Setup, SetupAsk, SetupCopyAsk,
    SetupId, StrapSize, apply, check, read_section, write_section,
};
use qymcad_math::{Angle, Length, Point3, Vec3};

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

/// A place 40 to 500 mm from the middle of the stock, any way round and any turn, on the table or on the stock: past
/// the 7 mm the stock reaches from its middle and the 22 a clamp of 30 mm reaches from its own.
fn beside() -> impl Strategy<Value = FixtureAt> {
    let stands = prop::sample::select(FixtureStands::ALL.to_vec());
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
    let rows = rows(&Asked { section, cut, held, setup, copy: copy.id });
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
