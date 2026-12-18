//! THE COPIES OF AN OPERATION: over seeded rows, grids and turns the path at every copy is the path of one moved by
//! the map of that copy - as many moves, as many cutting moves, each at its place, Z, kind, feed and way round kept,
//! the original first - and a drilling's holes go the same way; the count of copies is the count of the numbers and
//! the law refuses fewer than two, more than the most, and steps or angles of no size; laying operations at copies is
//! one step taken back by asking them cut once, refused when it changes nothing, and kept by a section written and
//! read back.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Cut, laid_by, set_up};
use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamRefusal, CamTool, CopiesAsk, DrillRecord, HoleEndKept, HoleMouthKept, HoleTaken, HolesFrom, HolesTaken,
    Made, ManualStep, OpCopies, OperationKind, PathOf, PathWork, RecordOp, SetupSide, StepWords, apply, check,
    read_section, write_section,
};
use qymcad_curve2::Map2;
use qymcad_doc::{PatternNumbers, RowNumbers};
use qymcad_math::{Angle, Length, Point2, Point3, Unit3, Vec2, tol};
use qymcad_toolpath::{Motion, MoveKind, Toolpath};

/// The most copies an operation is laid at, the original counted (`MOST_COPIES` of `src/copies.rs`).
const MOST_COPIES: usize = 2_000;

/// The moves of a path of a cut.
fn moves_of(path: &PathOf) -> &Toolpath {
    match &path.work {
        PathWork::Moves(toolpath) => toolpath,
        PathWork::Cycles(_) => panic!("the cycles of a drilling where moves were asked"),
    }
}

/// A row of `count` copies `step` apart.
fn row(count: usize, step: Vec2) -> RowNumbers {
    RowNumbers { count, step }
}

/// How the copies of a pattern drawn spread round its centre.
#[derive(Clone, Copy, Debug)]
enum Spread {
    /// Over a whole turn.
    Whole,
    /// Over a quarter of one.
    Quarter,
}

/// A pattern drawn: its numbers, and the map of every copy worked out here from them, the original first.
#[derive(Clone, Debug)]
enum PatternDraw {
    /// A row.
    Row {
        /// How many.
        count: u32,
        /// From one to the next.
        step: Vec2,
    },
    /// A grid, row by row.
    Grid {
        /// How many along a row.
        columns: u32,
        /// How many rows.
        rows: u32,
        /// From one to the next along a row.
        along: Vec2,
        /// From one row to the next.
        across: Vec2,
    },
    /// A turn.
    Turn {
        /// How many.
        count: u32,
        /// About where.
        centre: Point2,
        /// Over how much.
        spread: Spread,
    },
}

/// A count of `n`.
fn count_of(n: u32) -> usize {
    usize::try_from(n).expect("a count")
}

impl PatternDraw {
    /// Its numbers as the CAD keeps them.
    fn numbers(&self) -> PatternNumbers {
        match *self {
            PatternDraw::Row { count, step } => {
                PatternNumbers::Linear { first: row(count_of(count), step), second: None }
            }
            PatternDraw::Grid { columns, rows, along, across } => PatternNumbers::Linear {
                first: row(count_of(columns), along),
                second: Some(row(count_of(rows), across)),
            },
            PatternDraw::Turn { count, centre, spread } => {
                PatternNumbers::Circular { centre, count: count_of(count), total: Angle::degrees(total_of(spread)) }
            }
        }
    }

    /// The map of every copy: a shift by the steps for a row and a grid, a turn by an even share of the spread.
    fn maps(&self) -> Vec<Map2> {
        match *self {
            PatternDraw::Row { count, step } => (0..count).map(|k| Map2::shift(step * f64::from(k))).collect(),
            PatternDraw::Grid { columns, rows, along, across } => (0..rows)
                .flat_map(|r| (0..columns).map(move |c| Map2::shift(along * f64::from(c) + across * f64::from(r))))
                .collect(),
            PatternDraw::Turn { count, centre, spread } => {
                let step = total_of(spread) / f64::from(count);
                (0..count).map(|k| Map2::turn(centre, Angle::degrees(step * f64::from(k)))).collect()
            }
        }
    }
}

/// The degrees a spread covers.
fn total_of(spread: Spread) -> f64 {
    match spread {
        Spread::Whole => 360.0,
        Spread::Quarter => 90.0,
    }
}

/// A step of a row: at least 1 mm long, so no two copies stand at one place.
fn step_draw() -> impl Strategy<Value = Vec2> {
    (1.0..60.0f64, -60.0..60.0f64).prop_map(|(x, y)| Vec2 { x, y })
}

/// A row of 2 to 6, a grid of 2 to 3 by 2 to 3, or a turn of 2 to 8 over a whole or a quarter turn.
fn pattern_draw() -> impl Strategy<Value = PatternDraw> {
    prop_oneof![
        (2u32..7, step_draw()).prop_map(|(count, step)| PatternDraw::Row { count, step }),
        (2u32..4, 2u32..4, step_draw(), step_draw()).prop_map(|(columns, rows, along, across)| PatternDraw::Grid {
            columns,
            rows,
            along,
            across: Vec2 { x: across.y, y: across.x },
        }),
        (2u32..9, -50.0..50.0f64, -50.0..50.0f64, prop_oneof![Just(Spread::Whole), Just(Spread::Quarter)])
            .prop_map(|(count, x, y, spread)| PatternDraw::Turn { count, centre: Point2 { x, y }, spread }),
    ]
}

/// Whether `laid` is `one` again at every map of `maps` in turn: as many moves, each of the same kind and feed, its
/// end and its centre carried in XY by the map of its copy, its Z and its way round kept.
fn is_moved_copies(one: &Toolpath, maps: &[Map2], laid: &Toolpath) -> Result<(), TestCaseError> {
    let size = one.moves().len();
    prop_assert_eq!(laid.moves().len(), size * maps.len(), "the moves of the copies");
    let cuts = |path: &Toolpath| path.moves().iter().filter(|step| step.kind() == MoveKind::Cut).count();
    prop_assert_eq!(cuts(laid), cuts(one) * maps.len(), "the cutting moves of the copies");
    prop_assert_eq!(&laid.moves()[..size], one.moves(), "the original is not the first copy");
    let near = |a: Point2, b: Point2| a.distance(b) <= tol::SAME_POINT.mm;
    for (copy, map) in maps.iter().enumerate() {
        for (at, step) in one.moves().iter().enumerate() {
            let moved = &laid.moves()[copy * size + at];
            let what = format!("copy {copy}, move {at}");
            prop_assert_eq!(moved.kind(), step.kind(), "{}", what);
            prop_assert_eq!(moved.motion().feed(), step.motion().feed(), "{}", what);
            prop_assert_eq!(moved.motion().shape(), step.motion().shape(), "{}", what);
            let z = moved.to().z;
            prop_assert!(z.to_bits() == step.to().z.to_bits(), "{what}: Z {z} not {}", step.to().z);
            prop_assert!(near(moved.to().flat(), map.point(step.to().flat())), "{what}: at {:?}", moved.to());
            if let Motion::Arc { arc, .. } = step.motion() {
                let Motion::Arc { arc: moved_arc, .. } = moved.motion() else {
                    return Err(TestCaseError::fail(format!("{what}: an arc moved into another motion")));
                };
                prop_assert_eq!(moved_arc.turn, arc.turn, "{}: the way round", what);
                prop_assert!(near(moved_arc.centre, map.point(arc.centre)), "{what}: the centre");
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn the_path_at_every_copy_of_a_row_a_grid_or_a_turn_is_the_path_of_one_moved_by_its_map(
        draw in pattern_draw(),
    ) {
        let held = set_up(1);
        let draft = held.contour(0);
        let cut = Cut { side: SetupSide::Top, kind: &draft.kind, tool: &draft.tool };
        let copies = OpCopies::Laid(draw.numbers());
        let maps = draw.maps();
        prop_assert_eq!(copies.count(), maps.len());
        prop_assert_eq!(copies.refused(), None);
        let theirs = copies.maps();
        prop_assert_eq!(theirs.len(), maps.len());
        for (map, wanted) in theirs.iter().zip(&maps) {
            prop_assert!(map.same_as(*wanted), "{map:?} is not {wanted:?}");
        }
        let one = laid_by(&held, cut, &OpCopies::One).expect("the path of one");
        let laid = laid_by(&held, cut, &copies).expect("the path at every copy");
        prop_assert_eq!(laid.frame, one.frame);
        is_moved_copies(moves_of(&one), &maps, moves_of(&laid))?;
    }
}

#[test]
fn the_cycles_of_a_drilling_at_copies_drill_every_hole_at_every_copy() {
    let held = set_up(1);
    let hole = HoleTaken {
        faces: Vec::new(),
        top: Point3 { x: 5.0, y: 5.0, z: 10.0 },
        down: Unit3::Z.reversed(),
        diameter: Length::mm(5.0),
        depth: Length::mm(5.0),
        end: HoleEndKept::Through,
        mouth: HoleMouthKept::Plain,
    };
    let holes = HolesTaken { part: held.parts[0], holes: vec![hole], from: HolesFrom::Copy { imports: 1 } };
    let kind = OperationKind::Drill(DrillRecord::of(holes).expect("a drilling of a hole"));
    let tool = CamTool::fresh_drill(Length::mm(5.0));
    let cut = Cut { side: SetupSide::Top, kind: &kind, tool: &tool };
    let along = Vec2 { x: 25.0, y: 0.0 };
    let draw = PatternDraw::Grid { columns: 3, rows: 2, along, across: Vec2 { x: 0.0, y: 40.0 } };
    let maps = draw.maps();
    let one = laid_by(&held, cut, &OpCopies::One).expect("the cycles of one");
    let laid = laid_by(&held, cut, &OpCopies::Laid(draw.numbers())).expect("the cycles at every copy");
    let PathWork::Cycles(one) = &one.work else { panic!("a drilling of one laid as moves") };
    let PathWork::Cycles(laid) = &laid.work else { panic!("a drilling at copies laid as moves") };
    assert_eq!(laid.feeds, one.feeds);
    assert_eq!(laid.cycles.len(), one.cycles.len() * maps.len());
    assert_eq!(laid.drawn.len(), one.drawn.len() * maps.len());
    for (copy, map) in maps.iter().enumerate() {
        for (at, cycle) in one.cycles.iter().enumerate() {
            let moved = laid.cycles[copy * one.cycles.len() + at].spec();
            let spec = cycle.spec();
            assert_eq!(moved.holes.len(), spec.holes.len());
            for (got, hole) in moved.holes.iter().zip(&spec.holes) {
                assert!(got.distance(map.point(*hole)) <= tol::SAME_POINT.mm, "copy {copy}: a hole at {got:?}");
            }
            assert_eq!(moved.start.to_bits(), spec.start.to_bits(), "copy {copy}: the start");
            assert_eq!(moved.retract.to_bits(), spec.retract.to_bits(), "copy {copy}: the retract");
            assert_eq!(moved.bottom.to_bits(), spec.bottom.to_bits(), "copy {copy}: the bottom");
        }
    }
}

/// Copies asked, how many times they cut, and whether the law takes them.
struct Counted {
    /// What is asked.
    what: &'static str,
    /// The copies.
    copies: OpCopies,
    /// How many times it is cut.
    count: usize,
    /// Whether the law refuses them.
    refused: Refused,
}

/// What the law says of copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refused {
    /// They hold.
    No,
    /// They are refused.
    Yes,
}

#[test]
fn the_count_of_copies_is_the_count_of_their_numbers_and_the_law_refuses_too_few_too_many_and_steps_of_no_size() {
    let along = Vec2 { x: 10.0, y: 0.0 };
    let across = Vec2 { x: 0.0, y: 10.0 };
    let linear =
        |first: RowNumbers, second: Option<RowNumbers>| OpCopies::Laid(PatternNumbers::Linear { first, second });
    let turn = |centre: Point2, count: usize, degrees: f64| {
        OpCopies::Laid(PatternNumbers::Circular { centre, count, total: Angle::degrees(degrees) })
    };
    let still = Vec2 { x: 0.0, y: 0.0 };
    let nan = Vec2 { x: f64::NAN, y: 0.0 };
    let o = Point2 { x: 0.0, y: 0.0 };
    let case = |what, copies, count, refused| Counted { what, copies, count, refused };
    let cases = [
        case("once", OpCopies::One, 1, Refused::No),
        case("a row of 2", linear(row(2, along), None), 2, Refused::No),
        case("a row of 1", linear(row(1, along), None), 1, Refused::Yes),
        case("a row of none", linear(row(0, along), None), 0, Refused::Yes),
        case("a row of the most", linear(row(MOST_COPIES, along), None), MOST_COPIES, Refused::No),
        case("a row past the most", linear(row(MOST_COPIES + 1, along), None), MOST_COPIES + 1, Refused::Yes),
        case("a grid of the most", linear(row(40, along), Some(row(50, across))), 2_000, Refused::No),
        case("a grid past the most", linear(row(41, along), Some(row(50, across))), 2_050, Refused::Yes),
        case("a grid of no rows", linear(row(4, along), Some(row(0, across))), 0, Refused::Yes),
        case("a row standing still", linear(row(3, still), None), 3, Refused::Yes),
        case("one column standing still", linear(row(1, still), Some(row(3, across))), 3, Refused::No),
        case("a row of no number", linear(row(3, nan), None), 3, Refused::Yes),
        case("a turn of 6", turn(o, 6, 360.0), 6, Refused::No),
        case("a turn of 1", turn(o, 1, 360.0), 1, Refused::Yes),
        case("a turn over nothing", turn(o, 6, 0.0), 6, Refused::Yes),
        case("a turn about no place", turn(Point2 { x: f64::NAN, y: 0.0 }, 6, 360.0), 6, Refused::Yes),
        case("a turn of the most", turn(o, MOST_COPIES, 360.0), MOST_COPIES, Refused::No),
        case("a turn past the most", turn(o, MOST_COPIES + 1, 360.0), MOST_COPIES + 1, Refused::Yes),
    ];
    let held = set_up(1);
    let draft = held.contour(0);
    let cut = Cut { side: SetupSide::Top, kind: &draft.kind, tool: &draft.tool };
    let bad = CamRefusal::CopiesBad { most: MOST_COPIES };
    for case in cases {
        let what = case.what;
        assert_eq!(case.copies.count(), case.count, "{what}");
        assert_eq!(case.copies.maps().len(), case.count, "{what}: a map for every copy");
        let refusal = match case.refused {
            Refused::No => None,
            Refused::Yes => Some(bad),
        };
        assert_eq!(case.copies.refused(), refusal, "{what}");
        if case.refused == Refused::Yes {
            assert_eq!(laid_by(&held, cut, &case.copies).err(), Some(bad), "{what}: laid");
        }
    }
    assert_eq!(OpCopies::One.maps(), vec![Map2::IDENTITY]);
}

#[test]
fn laying_operations_at_copies_is_one_step_taken_back_by_cutting_them_once_and_kept_by_a_section_read_back() {
    let mut held = set_up(1);
    let first = held.add_row(RecordOp::AddOperation(Box::new(held.contour(0))));
    let second = held.add_row(RecordOp::AddOperation(Box::new(held.contour(0))));
    let words = StepWords::new("turn the clamp").expect("words");
    let step = held.add_row(RecordOp::AddManual(ManualStep { setup: held.setups[0], words }));
    let before = held.section.clone();
    let ask = |rows, copies| CamOp::Record(RecordOp::ChangeCopies(CopiesAsk { rows, copies }));
    let three = OpCopies::Laid(PatternNumbers::Linear { first: row(3, Vec2 { x: 30.0, y: 0.0 }), second: None });
    let laid = apply(&before, &ask(vec![first, second], three)).expect("laid at copies");
    assert_eq!(laid.made, Made::Operations(vec![first, second]));
    for id in [first, second] {
        let op = laid.section.operation(id).expect("the operation");
        assert_eq!(op.copies, three);
        let mut once = op.clone();
        once.copies = OpCopies::One;
        assert_eq!(Some(&once), before.operation(id), "more than its copies changed");
    }
    assert_eq!(read_section(&laid.change.main).as_ref(), Ok(&laid.section), "the change is not the section after");
    let written = write_section(&laid.section).expect("written");
    assert_eq!(read_section(&written).as_ref(), Ok(&laid.section), "a section of copies read back");
    // asked cut once again: the section before, and a section of no copies writes none
    let back = apply(&laid.section, &ask(vec![first, second], OpCopies::One)).expect("cut once again");
    assert_eq!(back.section, before);
    let text = String::from_utf8(write_section(&before).expect("written")).expect("text");
    assert!(!text.contains("copies:"), "a section of no copies writes them");
    // one of the two laid already: the other is laid, so the step is taken
    let half = apply(&before, &ask(vec![first], three)).expect("one laid").section;
    assert_eq!(check(&half, &ask(vec![first, second], three)), None);
    // refused: nothing asked, a manual step, a row gone, nothing changed, copies that break their law
    let gone = qymcad_cam::OperationId::of_raw(99);
    let one_copy = OpCopies::Laid(PatternNumbers::Linear { first: row(1, Vec2 { x: 30.0, y: 0.0 }), second: None });
    assert_eq!(check(&before, &ask(Vec::new(), three)), Some(CamRefusal::NothingToAdd));
    assert_eq!(check(&before, &ask(vec![step], three)), Some(CamRefusal::NoSuchOperation { operation: step }));
    assert_eq!(check(&before, &ask(vec![first, gone], three)), Some(CamRefusal::NoSuchOperation { operation: gone }));
    assert_eq!(
        check(&laid.section, &ask(vec![first, second], three)),
        Some(CamRefusal::OperationUnchanged { operation: first })
    );
    assert_eq!(
        check(&before, &ask(vec![first], OpCopies::One)),
        Some(CamRefusal::OperationUnchanged { operation: first })
    );
    assert_eq!(check(&before, &ask(vec![first], one_copy)), Some(CamRefusal::CopiesBad { most: MOST_COPIES }));
}
