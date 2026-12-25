//! AN ARC IS WRITTEN SO THAT THE CONTROLLER GOES THE WAY LAID, however short it is. A controller takes an arc whose end
//! stands where it starts, or a hair behind it, for a whole turn; the places it is told are rounded to its digits, so a
//! short arc must never reach it as one. Over every built-in controller, every way of giving a centre and a place, and
//! both units, generated arcs from a hundredth of the last digit to nearly a whole turn are written, read back by the
//! rule of a controller, and as long as laid and where they were laid. The same rounding never loses a word of cutter
//! compensation.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use core::f64::consts::TAU;

use common::{CatalogueNames, END_MILL, Swap, arc, controller, feed, line, rapid, spindle, swapped, tool};
use proptest::prelude::*;
use proptest::test_runner::TestRunner;
use qymcad_curve2::Ends2;
use qymcad_curve2::Winding;
use qymcad_math::{Point2, Point3};
use qymcad_phrase::DisplayName;
use qymcad_post::{Controller, Job, PostRefusal, ProgramInfo, ProgramUnits, built_in_controllers, emit};
use qymcad_toolpath::{
    CompSide, FeedRef, FeedTable, Move, MoveKind, Program, ProgramWriter, Toolpath, ToolpathWriter, WorkOffset,
};

/// How far the path goes straight out after the arc, mm.
const OUT: f64 = 10.0;

/// The least travel a controller tells from none, radians: GRBL's own (`ARC_ANGULAR_TRAVEL_EPSILON`).
const LEAST_TRAVEL: f64 = 5e-7;

/// How far the way read back may be from the one laid, in the units of the program at three decimals: its length, and
/// the middle of the arc off the way. The ends and the centre are rounded by half a unit each.
const LENGTH_OFF: f64 = 0.012;
const MIDDLE_OFF: f64 = 0.003;

/// How the centre of an arc is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Centre {
    /// `I J` from the start.
    Incremental,
    /// `I J` as a place.
    Absolute,
    /// `R`.
    Radius,
}

/// What a program is written for and how: a controller, its centres, and the units of the program.
#[derive(Clone, Debug)]
struct WrittenFor {
    /// The controller.
    controller: Dialect,
    /// The units.
    units: ProgramUnits,
}

/// A controller as the checks take it.
#[derive(Clone, Debug)]
enum Dialect {
    /// A built-in one, by its id: every one gives its centres from the start.
    BuiltIn(String),
    /// GRBL with its centres given as told.
    Centres(Centre),
    /// GRBL told every place from the one before.
    FromTheLast,
    /// GRBL turning a quarter at most in one block.
    Quarters,
}

impl Dialect {
    /// The controller.
    fn controller(&self) -> Controller {
        let swap = match self {
            Dialect::BuiltIn(id) => return controller(id),
            Dialect::Centres(Centre::Incremental) => return controller("grbl"),
            Dialect::Centres(Centre::Absolute) => {
                Swap { from: "arcs: (centre: Incremental,", to: "arcs: (centre: Absolute," }
            }
            Dialect::Centres(Centre::Radius) => {
                Swap { from: "arcs: (centre: Incremental,", to: "arcs: (centre: Radius," }
            }
            Dialect::FromTheLast => Swap { from: "distance: Absolute", to: "distance: Incremental" },
            Dialect::Quarters => Swap { from: "max_sweep_deg: 360.0", to: "max_sweep_deg: 90.0" },
        };
        Controller::parse(swapped("grbl", swap).as_bytes()).expect("the controller reads")
    }

    /// How it gives the centre of an arc.
    fn centre(&self) -> Centre {
        match self {
            Dialect::BuiltIn(_) | Dialect::FromTheLast | Dialect::Quarters => Centre::Incremental,
            Dialect::Centres(centre) => *centre,
        }
    }
}

/// A straight feed to `to`.
fn cut(to: Point3) -> Move {
    line(MoveKind::Cut, to, FeedRef::Cut)
}

/// The feeds of the path.
fn feeds() -> FeedTable {
    FeedTable { cut: feed(800.0), plunge: feed(200.0) }
}

/// The program of `path`: a tool, the spindle and the path.
fn program(path: &Toolpath) -> Program {
    let mut writer = ProgramWriter::new();
    writer.tool_change(tool(&END_MILL));
    writer.spindle(spindle(18_000.0)).expect("a tool is in");
    writer.toolpath(path).expect("the spindle turns");
    writer.finish()
}

/// `path` written as `asked`.
fn written(path: &Toolpath, asked: &WrittenFor, names: &CatalogueNames) -> Result<String, PostRefusal> {
    let info = ProgramInfo {
        name: DisplayName::Given("Arc".to_owned()),
        number: 1001,
        units: asked.units,
        offset: WorkOffset::FIRST,
    };
    let program = program(path);
    emit(Job { program: &program, info: &info, names }, &asked.controller.controller())
        .map(|code| code.text().to_owned())
}

/// An arc laid: about `centre`, from the angle `from` round by `sweep` one way or the other.
#[derive(Clone, Copy, Debug)]
struct Laid {
    centre: Point2,
    radius: f64,
    from: f64,
    sweep: f64,
    turn: Winding,
    /// How far it goes down on the way round.
    down: f64,
}

impl Laid {
    /// The place at `share` of the sweep, seen from above.
    fn at(self, share: f64) -> Point2 {
        let sign = match self.turn {
            Winding::CounterClockwise => 1.0,
            Winding::Clockwise => -1.0,
        };
        let angle = self.from + sign * self.sweep * share;
        Point2 { x: self.centre.x + self.radius * angle.cos(), y: self.centre.y + self.radius * angle.sin() }
    }

    /// The path: over the start, down, round, and out by a straight cut.
    fn path(self) -> Toolpath {
        let mut path = ToolpathWriter::new(feeds());
        let (start, end) = (self.at(0.0), Point3::at(self.at(1.0), -1.0 - self.down));
        path.push(rapid(MoveKind::Rapid, Point3::at(start, 5.0))).expect("over the start");
        path.push(line(MoveKind::Plunge, Point3::at(start, -1.0), FeedRef::Plunge)).expect("down");
        path.push(arc(end, self.centre, self.turn)).expect("round");
        path.push(cut(Point3 { x: end.x + OUT, ..end })).expect("out");
        path.finish()
    }
}

/// A stretch of the way a controller goes, seen from above.
#[derive(Clone, Copy, Debug)]
enum Gone {
    /// Straight.
    Straight(Ends2),
    /// Round `middle` at `radius` by `travel` radians.
    Round {
        /// The centre.
        middle: Point2,
        /// The radius.
        radius: f64,
        /// How far.
        travel: f64,
    },
}

impl Gone {
    /// How long it is.
    fn length(self) -> f64 {
        match self {
            Gone::Straight(ends) => ends.start.distance(ends.end),
            Gone::Round { radius, travel, .. } => radius * travel,
        }
    }

    /// How far `place` stands off it: off the whole circle of a round one, whose length tells how much of it is gone.
    fn off(self, place: Point2) -> f64 {
        match self {
            Gone::Straight(Ends2 { start, end }) => {
                let along = end - start;
                let share = ((place - start).dot(along) / along.dot(along).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
                place.distance(start + along * share)
            }
            Gone::Round { middle, radius, .. } => (place.distance(middle) - radius).abs(),
        }
    }
}

/// THE WAY A CONTROLLER GOES IN THE PLAN over the fed blocks of `text`: a straight feed between its ends, an arc by the
/// travel from its start to its end about its centre, given as `centre`, a travel of nothing or less taken for a whole
/// turn more. A place is told from the last one between `G91` and `G90`.
fn way_gone(text: &str, centre: Centre) -> Vec<Gone> {
    let (mut at, mut mode, mut from_last, mut way) = (Point2 { x: 0.0, y: 0.0 }, 0, false, Vec::new());
    for block in text.lines() {
        let code = block.split([';', '(']).next().unwrap_or_default();
        let words: Vec<&str> = code.split_whitespace().filter(|word| !word.starts_with('N')).collect();
        let value = |name: &str| words.iter().find_map(|word| word.strip_prefix(name)?.parse::<f64>().ok());
        for word in &words {
            match word.strip_prefix('G').and_then(|code| code.parse::<u32>().ok()) {
                Some(shape @ 0..=3) => mode = shape,
                Some(90) => from_last = false,
                Some(91) => from_last = true,
                Some(_) | None => {}
            }
        }
        let radius = value("R");
        if value("X").is_none() && value("Y").is_none() && value("I").is_none() && radius.is_none() {
            continue;
        }
        let home = if from_last { at } else { Point2 { x: 0.0, y: 0.0 } };
        let place = |told: Option<f64>, home: f64, last: f64| told.map_or(last, |told| home + told);
        let to = Point2 { x: place(value("X"), home.x, at.x), y: place(value("Y"), home.y, at.y) };
        if mode == 1 {
            way.push(Gone::Straight(Ends2 { start: at, end: to }));
        } else if mode > 1 {
            let sign = if mode == 3 { 1.0 } else { -1.0 };
            let (i, j) = (value("I").unwrap_or(0.0), value("J").unwrap_or(0.0));
            let chord = to - at;
            let middle = match centre {
                Centre::Incremental => Point2 { x: at.x + i, y: at.y + j },
                Centre::Absolute => Point2 { x: i, y: j },
                Centre::Radius => {
                    let radius = radius.expect("the radius of an arc");
                    assert!(chord.length() > 0.0, "an arc by its radius to where it starts: {block}");
                    let off = sign * (radius * radius / chord.dot(chord) - 0.25).max(0.0).sqrt();
                    Point2 { x: at.x + chord.x / 2.0 - chord.y * off, y: at.y + chord.y / 2.0 + chord.x * off }
                }
            };
            let (start, end) = (at - middle, to - middle);
            let turned = sign * (start.x * end.y - start.y * end.x).atan2(start.dot(end));
            let travel = if turned <= LEAST_TRAVEL { turned + TAU } else { turned };
            way.push(Gone::Round { middle, radius: start.length(), travel });
        }
        at = to;
    }
    way
}

/// Every built-in controller, and GRBL giving its centres and its places every other way, in both units.
fn asked() -> impl Strategy<Value = WrittenFor> {
    let ids: Vec<String> = built_in_controllers().iter().map(|built| built.name.as_str().to_owned()).collect();
    let controller = prop_oneof![
        3 => prop::sample::select(ids).prop_map(Dialect::BuiltIn),
        1 => Just(Dialect::Centres(Centre::Absolute)),
        1 => Just(Dialect::Centres(Centre::Radius)),
        1 => Just(Dialect::FromTheLast),
        1 => Just(Dialect::Quarters),
    ];
    let units = prop_oneof![Just(ProgramUnits::Millimetres), Just(ProgramUnits::Inches)];
    (controller, units).prop_map(|seed| WrittenFor { controller: seed.0, units: seed.1 })
}

/// An arc of a radius of 0.1 to 500 mm, from 0.0000003 mm along it to 0.99 of a whole turn, half of them running along
/// one axis at a quarter of the circle, where the other axis keeps its digits; half going down on the way round.
fn laid() -> impl Strategy<Value = Laid> {
    let centre = (-300.0..300.0_f64, -300.0..300.0_f64).prop_map(|seed| Point2 { x: seed.0, y: seed.1 });
    let from = prop_oneof![0.0..TAU, (0_u8..4).prop_map(|quarter| f64::from(quarter) * TAU / 4.0)];
    let turn = prop_oneof![Just(Winding::CounterClockwise), Just(Winding::Clockwise)];
    let down = prop_oneof![Just(0.0), 0.0..2.0_f64];
    (centre, -1.0..2.7_f64, from, 0.0..1.0_f64, turn, down).prop_map(|seed| {
        let (centre, size, from, share, turn, down) = seed;
        let radius = 10_f64.powf(size);
        let least = 3e-7 / radius;
        Laid { centre, radius, from, sweep: least * (0.99 * TAU / least).powf(share), turn, down }
    })
}

/// An arc and what it is written for.
#[derive(Clone, Debug)]
struct ArcWritten {
    asked: WrittenFor,
    laid: Laid,
}

/// Every arc is read back in one run over one catalogue: reading the catalogue again for each took a minute a thousand.
#[test]
fn an_arc_of_any_length_is_read_back_as_it_was_laid() {
    let names = CatalogueNames::english();
    let mut runner =
        TestRunner::new(ProptestConfig { cases: 6000, failure_persistence: None, ..ProptestConfig::default() });
    let read_back = |seed: ArcWritten| {
        let ArcWritten { asked, laid } = seed;
        let text = written(&laid.path(), &asked, &names).map_err(|why| TestCaseError::fail(format!("{why:?}")))?;
        let unit = match asked.units {
            ProgramUnits::Millimetres => 1.0,
            ProgramUnits::Inches => 25.4,
        };
        let way = way_gone(&text, asked.controller.centre());
        let gone: f64 = way.iter().map(|stretch| stretch.length()).sum();
        let long = (laid.radius * laid.sweep + OUT) / unit;
        prop_assert!((gone - long).abs() <= LENGTH_OFF, "{gone} gone, {long} laid\n{text}");
        let middle = laid.at(0.5);
        let middle = Point2 { x: middle.x / unit, y: middle.y / unit };
        let off = way.iter().map(|stretch| stretch.off(middle)).fold(f64::INFINITY, f64::min);
        prop_assert!(off <= MIDDLE_OFF, "the middle of the arc stands {off} off the way\n{text}");
        Ok(())
    };
    let arcs = (asked(), laid()).prop_map(|seed| ArcWritten { asked: seed.0, laid: seed.1 });
    runner.run(&arcs, read_back).unwrap_or_else(|failure| panic!("{failure}"));
}

/// THE WORDS OF COMPENSATION GO ON AND OFF ALONG THE LEADS THEMSELVES: along leads of 2 mm each word is written once,
/// on a feed that moves; a lead in or a lead out shorter than a digit has no feed to go along, and the program is
/// refused in words rather than told to lead into the part, or left compensated.
#[test]
fn a_word_of_compensation_with_no_feed_to_go_along_is_refused_and_never_lost() {
    /// The leads of a cut: in and out.
    struct LeadsLaid {
        inward: f64,
        outward: f64,
    }
    let asked = WrittenFor { controller: Dialect::BuiltIn("linuxcnc".to_owned()), units: ProgramUnits::Millimetres };
    let at = |x: f64| Point3 { x, y: 0.0, z: -1.0 };
    let path = |leads: LeadsLaid| {
        let mut path = ToolpathWriter::new(feeds());
        path.push(rapid(MoveKind::Rapid, Point3 { z: 5.0, ..at(0.0) })).expect("over");
        path.push(line(MoveKind::Plunge, at(0.0), FeedRef::Plunge)).expect("down");
        path.compensate(CompSide::Left).expect("off so far");
        path.push(cut(at(leads.inward))).expect("in");
        path.push(cut(at(20.0))).expect("along");
        path.cancel().expect("on so far");
        path.push(cut(at(20.0 + leads.outward))).expect("out");
        path.finish()
    };
    let names = CatalogueNames::english();
    let text = written(&path(LeadsLaid { inward: 2.0, outward: 2.0 }), &asked, &names).expect("written");
    for word in ["G41", "G40"] {
        let told = text.lines().filter(|line| line.contains(word) && line.contains('X')).count();
        assert_eq!(told, 1, "{word} along a lead: {text}");
    }
    for leads in [LeadsLaid { inward: 1e-5, outward: 2.0 }, LeadsLaid { inward: 2.0, outward: 1e-5 }] {
        assert_eq!(written(&path(leads), &asked, &names), Err(PostRefusal::CompensationNoRoom), "no room for a word");
    }
}
