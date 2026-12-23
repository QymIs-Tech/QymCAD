//! What a file tells the controller of the radius of the cutter: a 40 x 30 outline laid by the profile of
//! `qymcad-toolpath` and written for every built-in controller, under every way of compensating, on both sides of its
//! chain and in both directions. Compensated in the program, no word of compensation is written; told to a controller
//! that reads none, the program is refused whole; told to one that reads it, every span goes on by `G41` or `G42` - the
//! side the span holds, turned by the inverse wear - with `D` and the number of the tool where the controller names
//! the register so, along a straight feed, and off by `G40` along a straight feed; between them the cutter is told the
//! line of the part where the radius is left to the controller, the centre where the wear alone is.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{CatalogueNames, controller};
use qymcad_curve2::{Bulge, Closure, Contour};
use qymcad_math::{Length, Point2};
use qymcad_phrase::DisplayName;
use qymcad_post::{CompensationRead, Job, PostRefusal, ProgramInfo, ProgramUnits, built_in_controllers, emit};
use qymcad_toolpath::{
    CompSide, Compensation, Direction, EndMill, Entry, Feed, FeedTable, FlatEndMillSize, Heights, HeightsSpec,
    InnerCorners, Lead, LeadSize, Leads, ProfileJob, Program, ProgramWriter, Side, SidedChain, Spindle, SpindleSpeed,
    SpindleTurn, StepDown, ToolChange, ToolDiameter, ToolNumber, Toolpath, WorkOffset,
};

/// How a controller names the register of the radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Register {
    /// It reads no compensation.
    NotRead,
    /// By `D` and the number of the tool, on the block compensation goes on in.
    Letter,
    /// By the tool change: the word of the side alone.
    WithTool,
}

/// A built-in controller and how it names the register of the radius.
struct Reads {
    /// Its id.
    id: &'static str,
    /// Its register.
    register: Register,
}

/// Every built-in controller.
const CONTROLLERS: [Reads; 10] = [
    Reads { id: "grbl", register: Register::NotRead },
    Reads { id: "grblhal", register: Register::NotRead },
    Reads { id: "linuxcnc", register: Register::Letter },
    Reads { id: "pathpilot", register: Register::Letter },
    Reads { id: "mach3", register: Register::Letter },
    Reads { id: "mach4", register: Register::Letter },
    Reads { id: "fanuc-0i", register: Register::Letter },
    Reads { id: "haas-ngc", register: Register::Letter },
    Reads { id: "sinumerik-iso", register: Register::Letter },
    Reads { id: "sinumerik", register: Register::WithTool },
];

/// The number of the tool: its register is `D3`.
const TOOL: u32 = 3;

/// The passes along the wall: 7 deep by 2.5 is three.
const PASSES: usize = 3;

/// The outline: 40 along X, 30 along Y, from the origin.
const SIZE: Point2 = Point2 { x: 40.0, y: 30.0 };

/// How far a place written stands off where it was laid: the rounding of three decimals and a hair.
const WRITTEN: f64 = 2e-3;

/// A contour asked: the side of the chain, the direction, the way of compensating.
#[derive(Clone, Copy, Debug)]
struct Asked {
    /// The side.
    side: Side,
    /// The direction.
    direction: Direction,
    /// The way of compensating.
    compensation: Compensation,
}

/// A contour laid and its program.
struct Made {
    /// The toolpath the profile laid.
    path: Toolpath,
    /// The program of it: a tool change to `TOOL`, the spindle, the toolpath.
    program: Program,
}

/// THE OUTLINE OF `SIZE` CUT AS `asked` by the profile: a 6 mm cutter, 7 deep by 2.5, straight leads of 2, straight
/// down, no stock - and its program.
fn made(asked: Asked) -> Made {
    let corners = [Point2 { x: 0.0, y: 0.0 }, Point2 { x: SIZE.x, y: 0.0 }, SIZE, Point2 { x: 0.0, y: SIZE.y }];
    let vertices: Vec<Bulge> = corners.iter().map(|&at| Bulge { at, bulge: 0.0 }).collect();
    let chain: Contour<usize> = Contour::of_bulges(&vertices, Closure::Closed).expect("a rectangle");
    let chains = [SidedChain { chain, side: asked.side }];
    let straight = Lead::Straight(LeadSize::new(Length::mm(2.0)).expect("a lead"));
    let size = FlatEndMillSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(20.0) };
    let job = ProfileJob {
        chains: &chains,
        tool: EndMill::new(size).expect("a mill"),
        heights: Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -7.0 }).expect("heights"),
        step_down: StepDown::new(Length::mm(2.5)).expect("a step"),
        stock_to_leave: Length::mm(0.0),
        finish: None,
        feeds: FeedTable { cut: Feed::new(800.0).expect("a feed"), plunge: Feed::new(200.0).expect("a feed") },
        leads: Leads { lead_in: straight, lead_out: straight },
        tabs: None,
        entry: Entry::Plunge,
        start: None,
        corners: InnerCorners::Rounded,
        direction: asked.direction,
        spindle: SpindleTurn::Clockwise,
        compensation: asked.compensation,
        between: qymcad_toolpath::Between::Lift,
        aside: None,
    };
    let path = job.toolpath().unwrap_or_else(|refusal| panic!("{asked:?}: {refusal:?}"));
    let mut writer = ProgramWriter::new();
    let number = ToolNumber::new(TOOL).expect("a tool number");
    let diameter = ToolDiameter::new(Length::mm(6.0)).expect("a diameter");
    writer.tool_change(ToolChange { number, about: DisplayName::Given("Flat 6".to_owned()), diameter });
    let speed = SpindleSpeed::new(18_000.0).expect("a speed");
    writer.spindle(Spindle::On { speed, turn: SpindleTurn::Clockwise }).expect("a tool is in");
    writer.toolpath(&path).expect("the spindle turns");
    Made { path, program: writer.finish() }
}

/// What names the program.
fn info() -> ProgramInfo {
    ProgramInfo {
        name: DisplayName::Given("Contour".to_owned()),
        number: 1001,
        units: ProgramUnits::Millimetres,
        offset: WorkOffset::FIRST,
    }
}

/// The word a side is told by.
fn word_of(side: CompSide) -> &'static str {
    match side {
        CompSide::Left => "G41",
        CompSide::Right => "G42",
    }
}

/// The words of a block: its comment cut off, its line number left out.
fn words(line: &str) -> Vec<&str> {
    let code = line.split([';', '(']).next().unwrap_or_default();
    code.split_whitespace().filter(|word| !word.starts_with('N')).collect()
}

/// A block that moves the cutter: its words and where the cutter stands after it, seen from above.
struct Block {
    /// The words.
    words: Vec<String>,
    /// Where the cutter stands after it.
    at: Point2,
}

impl Block {
    /// The word of compensation it holds, if any.
    fn compensation(&self) -> Option<&str> {
        self.words.iter().map(String::as_str).find(|word| matches!(*word, "G41" | "G42" | "G40"))
    }

    /// Whether it moves along a straight line: no word of an arc, no centre and no radius of one.
    fn straight(&self) -> bool {
        let arc = |word: &&String| {
            matches!(word.as_str(), "G2" | "G3" | "G02" | "G03")
                || ["I", "J", "K", "R", "CR"].iter().any(|letter| word.starts_with(*letter))
        };
        !self.words.iter().any(|word| arc(&word))
    }
}

/// Every block of `text` that moves the cutter, with where it stands after it: the axes a block leaves out keep their
/// value, as a modal controller keeps them.
fn moving_blocks(text: &str) -> Vec<Block> {
    let mut at = Point2 { x: f64::NAN, y: f64::NAN };
    let mut out = Vec::new();
    for line in text.lines() {
        let words = words(line);
        let axis = |letter: char| words.iter().find_map(|word| word.strip_prefix(letter)?.parse::<f64>().ok());
        let moved = ['X', 'Y', 'Z'].into_iter().any(|letter| axis(letter).is_some());
        at = Point2 { x: axis('X').unwrap_or(at.x), y: axis('Y').unwrap_or(at.y) };
        if moved {
            out.push(Block { words: words.iter().map(|word| (*word).to_owned()).collect(), at });
        }
    }
    out
}

/// How far `at` stands from the outline, inside or out.
fn off_the_outline(at: Point2) -> f64 {
    let past_x = (-at.x).max(at.x - SIZE.x).max(0.0);
    let past_y = (-at.y).max(at.y - SIZE.y).max(0.0);
    if past_x > 0.0 || past_y > 0.0 {
        return past_x.hypot(past_y);
    }
    at.x.min(SIZE.x - at.x).min(at.y).min(SIZE.y - at.y)
}

/// The word every span of a contour cut with the spindle clockwise is told by: the cutter left of a climb cut, right
/// of a conventional one, the inverse wear the other way round; `None` compensated in the program.
fn side_word(asked: Asked) -> Option<&'static str> {
    let kept = match asked.direction {
        Direction::Climb => CompSide::Left,
        Direction::Conventional => CompSide::Right,
    };
    match asked.compensation {
        Compensation::InComputer => None,
        Compensation::InControl | Compensation::Wear => Some(word_of(kept)),
        Compensation::InverseWear => Some(word_of(kept.other())),
    }
}

/// THE FILE OF A CONTOUR TOLD TO A CONTROLLER THAT READS IT: the spans go on and off in turn, each on along a straight
/// feed by the word of its side with the register as `register` names it, off by `G40` along a straight feed; the
/// cutter told between them stands `between` off the outline.
fn told_as_its_spans(text: &str, made: &Made, register: Register, between: f64) -> Vec<String> {
    let mut on = false;
    let mut sides = Vec::new();
    for block in moving_blocks(text) {
        let line = block.words.join(" ");
        match block.compensation() {
            Some(word @ ("G41" | "G42")) => {
                assert!(!on, "on while on: {line}");
                assert!(block.straight(), "on along an arc: {line}");
                let named = block.words.iter().any(|held| held == &format!("D{TOOL}"));
                let any_register = block.words.iter().any(|held| held.starts_with('D'));
                match register {
                    Register::Letter => assert!(named, "no register D{TOOL}: {line}"),
                    Register::WithTool => assert!(!any_register, "a register the tool change chose: {line}"),
                    Register::NotRead => panic!("told to a controller that reads none: {line}"),
                }
                sides.push(word.to_owned());
                on = true;
            }
            Some("G40") => {
                assert!(on, "off while off: {line}");
                assert!(block.straight(), "off along an arc: {line}");
                on = false;
            }
            Some(other) => panic!("not a word of compensation: {other}"),
            None => {}
        }
        if on {
            let off = off_the_outline(block.at);
            assert!((off - between).abs() <= WRITTEN, "{line} stands {off} off the outline, not {between}");
        }
    }
    assert!(!on, "compensation left on at the end");
    let told: Vec<&str> = made.path.spans().iter().map(|span| word_of(span.side())).collect();
    assert_eq!(sides, told, "the words of the sides are not those of the spans");
    sides
}

#[test]
fn the_table_of_controllers_is_every_built_in_one_and_says_what_each_reads() {
    let mut built_in: Vec<String> =
        built_in_controllers().into_iter().map(|built_in| built_in.name.as_str().to_owned()).collect();
    let mut listed: Vec<String> = CONTROLLERS.iter().map(|reads| reads.id.to_owned()).collect();
    built_in.sort();
    listed.sort();
    assert_eq!(listed, built_in);
    for reads in &CONTROLLERS {
        let read = controller(reads.id).compensates();
        let expected = match reads.register {
            Register::NotRead => CompensationRead::NotRead,
            Register::Letter | Register::WithTool => CompensationRead::Reads,
        };
        assert_eq!(read, expected, "{}", reads.id);
    }
}

#[test]
fn every_controller_is_told_the_radius_as_the_contour_is_compensated_on_every_side_and_direction() {
    let names = CatalogueNames::english();
    let info = info();
    for side in [Side::Outside, Side::Inside] {
        for direction in [Direction::Climb, Direction::Conventional] {
            for compensation in Compensation::ALL {
                let asked = Asked { side, direction, compensation };
                let laid = made(asked);
                for reads in &CONTROLLERS {
                    let case = format!("{} {asked:?}", reads.id);
                    let job = Job { program: &laid.program, info: &info, names: &names };
                    let written = emit(job, &controller(reads.id));
                    match (side_word(asked), reads.register) {
                        (None, _) => {
                            let written = written.unwrap_or_else(|refusal| panic!("{case}: {refusal:?}"));
                            let text = written.text();
                            let all = text.lines().flat_map(words);
                            let side_words = all.filter(|word| matches!(*word, "G41" | "G42")).count();
                            assert_eq!(side_words, 0, "{case}: a word of compensation in the program");
                            let moving = moving_blocks(text);
                            assert!(moving.iter().all(|block| block.compensation().is_none()), "{case}: a G40 moving");
                            assert!(laid.path.spans().is_empty(), "{case}: a span compensated in the program");
                        }
                        (Some(_), Register::NotRead) => {
                            assert_eq!(written.map(|_| ()), Err(PostRefusal::CompensationNotRead), "{case}");
                        }
                        (Some(word), Register::Letter | Register::WithTool) => {
                            let written = written.unwrap_or_else(|refusal| panic!("{case}: {refusal:?}"));
                            let text = written.text();
                            // the radius left to the controller: the line of the part; the wear alone: the centre
                            let between = if compensation == Compensation::InControl { 0.0 } else { 3.0 };
                            let sides = told_as_its_spans(text, &laid, reads.register, between);
                            assert_eq!(sides.len(), PASSES, "{case}: a span a pass");
                            assert!(sides.iter().all(|told| told == word), "{case}: {sides:?} for {word}");
                            let side_words = text.lines().flat_map(words).filter(|told| *told == word).count();
                            assert_eq!(side_words, PASSES, "{case}: a word of the side off a moving block");
                        }
                    }
                }
            }
        }
    }
}
