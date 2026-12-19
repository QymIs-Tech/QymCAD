//! The reference part of step 1 and what every check of the post reads: the built-in controllers, the operations of
//! the reference part as real programs of `qymcad-toolpath`, and the real words of the catalogue that say a name.
//!
//! The reference part: a 40 x 30 plate with R5 corners cut outside by a flat end mill of 6 mm (the path of the
//! centre is the outline offset by 3: corners R8 about (5,5), (35,5), (35,25), (5,25)), a bore of 10 mm cut inside
//! (the centre runs on a circle of 2 about (20,15), laid as two halves as the toolpath lays every circle), both in
//! two passes of 1.5 mm; and four holes on a 20 x 10 grid drilled 5 mm deep by a drill of 5 mm in pecks of 3 mm.
//! Two operations, two files per controller.

use std::sync::Arc;
use std::time::Duration;

use qymcad_curve2::Winding;
use qymcad_curve2::thread::Hand;
use qymcad_home::{BuiltIn, Resource, ResourceBytes};
use qymcad_math::{Length, Point2, Point3};
use qymcad_phrase::ShownWords;
use qymcad_phrase::{DisplayName, LanguageChoice, Phrase};
use qymcad_post::{Controller, ProgramInfo, ProgramUnits, built_in_controllers};
use qymcad_toolpath::WorkOffset;
use qymcad_toolpath::{
    ArcTo, Coolant, CycleReturn, DrillCycle, DrillSpec, Dwell, Feed, FeedRef, FeedTable, Motion, Move, MoveKind, Peck,
    Program, ProgramWriter, Spindle, SpindleSpeed, SpindleTurn, ToolChange, ToolDiameter, ToolNumber, ToolpathWriter,
};
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

/// The real words of the catalogue, in English, saying the names of a program.
pub(crate) struct CatalogueNames {
    words: Words,
}

impl CatalogueNames {
    /// The English words of the built-in catalogue.
    pub(crate) fn english() -> CatalogueNames {
        let words = Words::new(
            Arc::new(Catalogue::embedded()),
            &LanguageChoice::FollowSystem,
            &SystemLocale::stand_in("en"),
            KeyStyle::Plain,
        );
        CatalogueNames { words }
    }

    /// `phrase` in these words.
    pub(crate) fn say(&self, phrase: &Phrase) -> String {
        self.words.say(phrase)
    }
}

impl ShownWords for CatalogueNames {
    fn say(&self, phrase: &Phrase) -> String {
        self.words.say(phrase)
    }

    fn owned(&self) -> Arc<dyn ShownWords + Send + Sync> {
        Arc::new(self.words.clone())
    }
}

/// The text of a built-in file.
pub(crate) fn text_of(built_in: &BuiltIn) -> String {
    match &built_in.bytes {
        ResourceBytes::File(bytes) => String::from_utf8(bytes.clone()).expect("a built-in file is text"),
        ResourceBytes::Folder(_) => panic!("{} is a folder", built_in.name.as_str()),
    }
}

/// The comments of `text`, line by line.
pub(crate) fn comments(text: &str) -> Vec<String> {
    text.lines().filter_map(|line| comment_at(line).map(|at| line.split_at(at).1.to_owned())).collect()
}

/// Where the comment of `line` begins: the first `//` outside a string, a character after a backslash in a string
/// standing for itself.
fn comment_at(line: &str) -> Option<usize> {
    let mut inside = false;
    let mut escaped = false;
    for (at, character) in line.char_indices() {
        if inside {
            match character {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => inside = false,
                _ => {}
            }
        } else if character == '"' {
            inside = true;
        } else if line.get(at..).is_some_and(|rest| rest.starts_with("//")) {
            return Some(at);
        }
    }
    None
}

/// The text of the built-in file `id` among `built_ins`.
fn named(built_ins: &[BuiltIn], id: &str) -> String {
    built_ins.iter().find(|built_in| built_in.name.as_str() == id).map_or_else(|| panic!("no {id}"), text_of)
}

/// The RON text of the built-in controller `id`.
pub(crate) fn source_of(id: &str) -> String {
    named(&built_in_controllers(), id)
}

/// The text of the built-in profile of a machine `id`.
pub(crate) fn machine_source(id: &str) -> String {
    named(&qymcad_post::built_in_machines(), id)
}

/// The built-in controller `id`, read by the one reader of the resource kind.
pub(crate) fn controller(id: &str) -> Controller {
    Controller::read(ResourceBytes::File(source_of(id).into_bytes())).expect("a built-in controller reads")
}

/// The controller `id` with `from` replaced by `to` in its file; `from` must stand there exactly once, so a stale
/// row of a table fails instead of checking the unchanged file.
pub(crate) fn swapped(id: &str, swap: Swap) -> String {
    let source = source_of(id);
    assert_eq!(source.matches(swap.from).count(), 1, "`{}` stands once in {id}", swap.from);
    source.replacen(swap.from, swap.to, 1)
}

/// One replacement in a controller file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Swap {
    /// The text as the built-in file has it.
    pub from: &'static str,
    /// The text put in its place.
    pub to: &'static str,
}

/// An operation of the reference part, or a small program a check needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    /// The outline and the bore, two passes each, tool 1.
    Contour,
    /// The four holes in pecks, tool 2, back to the start level between holes.
    Drill,
    /// The four holes in one stroke each.
    DrillPlain,
    /// The four holes in one stroke each, a pause of half a second at the bottom.
    DrillDwell,
    /// The four holes in pecks breaking the chip.
    DrillChipBreak,
    /// The same holes, back to the retract plane between holes.
    DrillBackToRetract,
    /// The same holes drilled at the feed of the cut, 400 mm/min, the plunge 100.
    DrillAtTheCut,
    /// The four holes tapped right-hand.
    Tap,
    /// The four holes tapped left-hand.
    TapLeft,
    /// The four holes reamed: down and out at the feed.
    Ream,
    /// The four holes reamed with a pause of half a second at the bottom.
    ReamDwell,
    /// A tool, the spindle and a pause of half a second.
    Dwell,
    /// A tool change and nothing after it.
    ToolOnly,
    /// A note and nothing else: no tool.
    NoteOnly,
}

impl Operation {
    /// The program of the operation.
    pub(crate) fn program(self) -> Program {
        match self {
            Operation::Contour => contour(),
            Operation::Drill => drill(Peck::Steps { step: Length::mm(3.0) }, CycleReturn::Start),
            Operation::DrillPlain => drill(Peck::Whole, CycleReturn::Start),
            Operation::DrillDwell => {
                let dwell = Dwell::new(Duration::from_millis(500)).expect("a pause");
                drill(Peck::WholeDwell { dwell }, CycleReturn::Start)
            }
            Operation::DrillChipBreak => drill(Peck::ChipBreak { step: Length::mm(3.0) }, CycleReturn::Start),
            Operation::DrillBackToRetract => drill(Peck::Steps { step: Length::mm(3.0) }, CycleReturn::Retract),
            Operation::DrillAtTheCut => drill_at_the_cut(),
            Operation::Tap => drill(Peck::Tapped { hand: Hand::Right }, CycleReturn::Start),
            Operation::TapLeft => drill(Peck::Tapped { hand: Hand::Left }, CycleReturn::Start),
            Operation::Ream => drill(Peck::FedOut { dwell: None }, CycleReturn::Start),
            Operation::ReamDwell => {
                let dwell = Dwell::new(Duration::from_millis(500)).expect("a pause");
                drill(Peck::FedOut { dwell: Some(dwell) }, CycleReturn::Start)
            }
            Operation::Dwell => dwell(),
            Operation::ToolOnly => {
                let mut writer = ProgramWriter::new();
                writer.tool_change(tool(&END_MILL));
                writer.finish()
            }
            Operation::NoteOnly => {
                let mut writer = ProgramWriter::new();
                writer.note(DisplayName::Given("Setup 1".to_owned()));
                writer.finish()
            }
        }
    }

    /// What names the program: the reference name and number of the operation, in millimetres, on `G54`.
    pub(crate) fn info(self) -> ProgramInfo {
        let name = match self {
            Operation::Contour => "Contour",
            Operation::Drill
            | Operation::DrillPlain
            | Operation::DrillDwell
            | Operation::DrillChipBreak
            | Operation::DrillBackToRetract
            | Operation::DrillAtTheCut
            | Operation::Tap
            | Operation::TapLeft
            | Operation::Ream
            | Operation::ReamDwell => "Drill",
            Operation::Dwell | Operation::ToolOnly | Operation::NoteOnly => "Check",
        };
        let number = match self {
            Operation::Contour => 1001,
            Operation::Drill
            | Operation::DrillPlain
            | Operation::DrillDwell
            | Operation::DrillChipBreak
            | Operation::DrillBackToRetract
            | Operation::DrillAtTheCut
            | Operation::Tap
            | Operation::TapLeft
            | Operation::Ream
            | Operation::ReamDwell => 1002,
            Operation::Dwell | Operation::ToolOnly | Operation::NoteOnly => 1003,
        };
        ProgramInfo {
            name: DisplayName::Given(name.to_owned()),
            number,
            units: ProgramUnits::Millimetres,
            offset: WorkOffset::FIRST,
        }
    }
}

/// A tool of the reference part: its number, its name and its cutting diameter in millimetres.
struct Tool {
    number: u32,
    name: &'static str,
    diameter: f64,
}

/// The end mill of the profiles: T1, 6 mm.
const END_MILL: Tool = Tool { number: 1, name: "Flat end mill D6", diameter: 6.0 };

/// The drill of the holes: T2, 5 mm.
const DRILL: Tool = Tool { number: 2, name: "Drill D5", diameter: 5.0 };

/// The tool change of `tool`.
fn tool(tool: &Tool) -> ToolChange {
    ToolChange {
        number: ToolNumber::new(tool.number).expect("a tool number"),
        about: DisplayName::Given(tool.name.to_owned()),
        diameter: ToolDiameter::new(Length::mm(tool.diameter)).expect("a diameter"),
    }
}

/// A feed of `mm_per_min` millimetres per minute.
fn feed(mm_per_min: f64) -> Feed {
    Feed::new(mm_per_min).expect("a feed")
}

/// The spindle turning clockwise at `rpm`.
fn spindle(rpm: f64) -> Spindle {
    Spindle::On { speed: SpindleSpeed::new(rpm).expect("a speed"), turn: SpindleTurn::Clockwise }
}

/// An arc to `to` about `centre` turning `turn`, cutting.
fn arc(to: Point3, centre: Point2, turn: Winding) -> Move {
    Move::new(MoveKind::Cut, Motion::Arc { arc: ArcTo { to, centre, turn }, feed: FeedRef::Cut }).expect("an arc")
}

/// A straight move of `kind` to `to` at the feed `feed` names.
fn line(kind: MoveKind, to: Point3, feed: FeedRef) -> Move {
    Move::new(kind, Motion::Line { to, feed }).expect("a line")
}

/// A rapid of `kind` to `to`.
fn rapid(kind: MoveKind, to: Point3) -> Move {
    Move::new(kind, Motion::Rapid { to }).expect("a rapid")
}

/// The bore at depth `z`: the circle of 2 about (20,15) as two halves, counter-clockwise from (22,15).
fn bore(z: f64) -> [Move; 2] {
    let centre = Point2 { x: 20.0, y: 15.0 };
    [
        arc(Point3 { x: 18.0, y: 15.0, z }, centre, Winding::CounterClockwise),
        arc(Point3 { x: 22.0, y: 15.0, z }, centre, Winding::CounterClockwise),
    ]
}

/// The outline at depth `z`: clockwise (climb, outside) from the middle of the left side.
fn outline(z: f64) -> [Move; 9] {
    let cut = |x: f64, y: f64| line(MoveKind::Cut, Point3 { x, y, z }, FeedRef::Cut);
    let corner =
        |x: f64, y: f64, cx: f64, cy: f64| arc(Point3 { x, y, z }, Point2 { x: cx, y: cy }, Winding::Clockwise);
    [
        cut(-3.0, 25.0),
        corner(5.0, 33.0, 5.0, 25.0),
        cut(35.0, 33.0),
        corner(43.0, 25.0, 35.0, 25.0),
        cut(43.0, 5.0),
        corner(35.0, -3.0, 35.0, 5.0),
        cut(5.0, -3.0),
        corner(-3.0, 5.0, 5.0, 5.0),
        cut(-3.0, 15.0),
    ]
}

/// The contour operation: the bore, then the outline, two passes of 1.5 each.
fn contour() -> Program {
    let mut path = ToolpathWriter::new(FeedTable { cut: feed(1200.0), plunge: feed(300.0) });
    let mut moves = vec![rapid(MoveKind::Rapid, Point3 { x: 22.0, y: 15.0, z: 5.0 })];
    for z in [-1.5, -3.0] {
        moves.push(line(MoveKind::Plunge, Point3 { x: 22.0, y: 15.0, z }, FeedRef::Plunge));
        moves.extend(bore(z));
    }
    moves.push(rapid(MoveKind::Retract, Point3 { x: 22.0, y: 15.0, z: 5.0 }));
    moves.push(rapid(MoveKind::Rapid, Point3 { x: -3.0, y: 15.0, z: 5.0 }));
    for z in [-1.5, -3.0] {
        moves.push(line(MoveKind::Plunge, Point3 { x: -3.0, y: 15.0, z }, FeedRef::Plunge));
        moves.extend(outline(z));
    }
    moves.push(rapid(MoveKind::Retract, Point3 { x: -3.0, y: 15.0, z: 10.0 }));
    for step in moves {
        path.push(step).expect("a move of the reference");
    }
    let mut program = ProgramWriter::new();
    program.tool_change(tool(&END_MILL));
    program.spindle(spindle(18_000.0)).expect("a tool is in");
    program.coolant(Coolant::Flood);
    program.toolpath(&path.finish()).expect("the spindle turns");
    program.finish()
}

/// The holes of the reference part drilled in one stroke each at the feed of the cut, 400 mm/min, the plunge 100.
fn drill_at_the_cut() -> Program {
    let cycle = DrillCycle::new(DrillSpec {
        holes: vec![Point2 { x: 10.0, y: 10.0 }],
        start: 10.0,
        retract: 1.0,
        bottom: -5.0,
        peck: Peck::Whole,
        back: CycleReturn::Start,
        feed: FeedRef::Cut,
    })
    .expect("a cycle");
    let mut program = ProgramWriter::new();
    program.tool_change(tool(&DRILL));
    program.spindle(spindle(3000.0)).expect("a tool is in");
    program.drill(cycle, FeedTable { cut: feed(400.0), plunge: feed(100.0) }).expect("the spindle turns");
    program.finish()
}

/// The drilling operation going down as `peck`, the drill going `back` between holes.
fn drill(peck: Peck, back: CycleReturn) -> Program {
    let holes = vec![
        Point2 { x: 10.0, y: 10.0 },
        Point2 { x: 30.0, y: 10.0 },
        Point2 { x: 30.0, y: 20.0 },
        Point2 { x: 10.0, y: 20.0 },
    ];
    let cycle = DrillCycle::new(DrillSpec {
        holes,
        start: 10.0,
        retract: 1.0,
        bottom: -5.0,
        peck,
        back,
        feed: FeedRef::Plunge,
    })
    .expect("a cycle");
    let mut program = ProgramWriter::new();
    program.tool_change(tool(&DRILL));
    program.spindle(spindle(3000.0)).expect("a tool is in");
    program.coolant(Coolant::Flood);
    program.drill(cycle, FeedTable { cut: feed(100.0), plunge: feed(100.0) }).expect("the spindle turns");
    program.finish()
}

/// A tool, the spindle and a pause of half a second.
fn dwell() -> Program {
    let mut program = ProgramWriter::new();
    program.tool_change(tool(&END_MILL));
    program.spindle(spindle(18_000.0)).expect("a tool is in");
    program.dwell(Dwell::new(Duration::from_millis(500)).expect("a pause"));
    program.finish()
}
